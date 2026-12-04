use super::*;
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};

// All account IDs, grants and responses are inert fixture values. No transport,
// browser, desktop client, DPAPI store or user profile is touched in this suite.
struct Fake {
    steps: RefCell<VecDeque<(&'static str, Result<Value, Problem>)>>,
    operations: RefCell<Vec<&'static str>>,
}
impl Fake {
    fn new(steps: impl IntoIterator<Item = (&'static str, Result<Value, Problem>)>) -> Self {
        Self {
            steps: RefCell::new(steps.into_iter().collect()),
            operations: RefCell::default(),
        }
    }
    fn done(&self) {
        assert!(self.steps.borrow().is_empty());
    }
}
impl Endpoint for Fake {
    fn exchange(&self, origin: &str, op: Operation<'_>) -> Result<Value, Problem> {
        assert_eq!(origin, CODEBUDDY);
        let action = match op {
            Operation::Begin => "begin",
            Operation::Poll(state) => {
                assert_eq!(state, "fixture-state");
                "poll"
            }
            Operation::Accounts(_) => "accounts",
            Operation::Credits(_) => "credits",
            Operation::Renew(_) => "renew",
        };
        self.operations.borrow_mut().push(action);
        let (expected, result) = self
            .steps
            .borrow_mut()
            .pop_front()
            .expect("unexpected endpoint");
        assert_eq!(action, expected);
        result
    }
}
fn sample(uid: &str) -> Session {
    Session {
        origin: CODEBUDDY.into(),
        auth: Grant {
            access_token: "sample-access".into(),
            refresh_token: "sample-refresh".into(),
            uid: uid.into(),
            domain: "fixture".into(),
        },
    }
}
fn points() -> Value {
    json!({"code":0,"data":{"Packages":[{"CycleRemainCapacity":37.5}],"CreditGroups":[]}})
}
fn ticket(url: &str) -> Value {
    json!({"code":0,"data":{"state":"fixture-state","authUrl":url}})
}
fn start_ticket() -> Value {
    ticket("https://www.codebuddy.cn/login?state=fixture-state&platform=daozai")
}
fn accepted() -> Value {
    json!({"code":0,"data":{"accessToken":"fixture-only","refreshToken":"fixture-only-new"}})
}
fn accounts() -> Value {
    json!({"code":0,"data":{"accounts":[{"uid":"corp","enterpriseId":"corp-id"},{"uid":"alice"}]}})
}

#[test]
fn accepts_only_own_state_client_and_portal_and_never_an_external_destination() {
    let good = invitation(&start_ticket()).unwrap();
    assert_eq!(good.state, "fixture-state");
    assert_eq!(good.login.host_str(), Some("www.codebuddy.cn"));
    let short = invitation(&ticket(
        "https://www.codebuddy.cn/login?state=fixture-state",
    ))
    .unwrap();
    assert!(short
        .login
        .query_pairs()
        .any(|(k, v)| k == "platform" && v == "daozai"));
    for url in [
        "https://www.codebuddy.cn.evil.invalid/login?state=fixture-state",
        "http://www.codebuddy.cn/login?state=fixture-state",
        "https://www.codebuddy.cn:4431/login?state=fixture-state",
        "https://somebody@www.codebuddy.cn/login?state=fixture-state",
        "https://www.codebuddy.cn/other?state=fixture-state",
        "https://www.codebuddy.cn/login?state=wrong",
        "https://www.codebuddy.cn/login?state=fixture-state&state=another",
        "https://www.codebuddy.cn/login?state=fixture-state&platform=another",
        "https://www.codebuddy.cn/login?state=fixture-state&redirect_uri=https://bad.invalid",
        "https://www.codebuddy.cn/login?state=fixture-state#another",
    ] {
        assert!(invitation(&ticket(url)).is_err(), "{url}");
    }
}

#[test]
fn prior_island_grants_restore_without_login_cookie_sessions_and_mismatched_users_do_not() {
    let id = account_slot("alice");
    let record = json!({"origin":CODEBUDDY,"ua":"","cookie":"","auth":{
        "uid":"alice","accessToken":"sample-access","refreshToken":"sample-refresh","domain":""}});
    let bytes = serde_json::to_vec(&record).unwrap();
    let session = Session::decode(&bytes, &id).unwrap();
    let old_shape: Value = serde_json::from_slice(&session.encode().unwrap()).unwrap();
    assert_eq!(
        (old_shape["ua"].as_str(), old_shape["cookie"].as_str()),
        (Some(""), Some(""))
    );
    assert_eq!(old_shape["auth"]["uid"], "alice");
    let service = Fake::new([("credits", Ok(points()))]);
    let result = latest_balance(
        &service,
        &id,
        session,
        |_| panic!("valid grant should not be changed"),
        || panic!(),
    )
    .unwrap();
    assert_eq!(result.credits.unwrap().remaining, 37.5);
    service.done();
    assert!(Session::decode(&bytes, &account_slot("bob")).is_err());
    for wrong in [
        json!({"origin":CODEBUDDY,"cookie":"unused-placeholder","auth":null}),
        json!({"origin":"https://elsewhere.invalid","auth":record["auth"]}),
        json!({"origin":CODEBUDDY,"auth":{"uid":"alice","accessToken":"test\r\nX-Test:bad"}}),
    ] {
        assert!(Session::decode(&serde_json::to_vec(&wrong).unwrap(), &id).is_err());
    }
    assert!(!valid_slot("../profile") && !valid_slot("not-a-slot"));
}

#[test]
fn renewal_saves_the_rotated_grant_before_retry_and_preserves_unreturned_fields() {
    let id = account_slot("alice");
    let fresh = json!({"code":0,"data":{"accessToken":"new-sample"}});
    let service = Fake::new([
        ("credits", Err(Problem::Authorization)),
        ("renew", Ok(fresh)),
        ("credits", Err(Problem::Network)),
    ]);
    let committed = Cell::new(false);
    let result = latest_balance(
        &service,
        &id,
        sample("alice"),
        |s| {
            assert_eq!(
                (
                    s.auth.uid.as_str(),
                    s.auth.access_token.as_str(),
                    s.auth.refresh_token.as_str(),
                    s.auth.domain.as_str()
                ),
                ("alice", "new-sample", "sample-refresh", "fixture")
            );
            assert_eq!(&*service.operations.borrow(), &["credits", "renew"]);
            committed.set(true);
            Ok(true)
        },
        || panic!(),
    );
    assert!(committed.get() && matches!(result, Err(Problem::Network)));
    service.done();
}

#[test]
fn renewal_never_switches_accounts_or_recreates_a_removed_connection() {
    let id = account_slot("alice");
    let switched = json!({"code":0,"data":{"uid":"bob","accessToken":"new-sample"}});
    let service = Fake::new([
        ("credits", Err(Problem::Authorization)),
        ("renew", Ok(switched)),
    ]);
    assert!(matches!(
        latest_balance(&service, &id, sample("alice"), |_| panic!(), || panic!()),
        Err(Problem::Authorization)
    ));
    service.done();
    let service = Fake::new([
        ("credits", Err(Problem::Authorization)),
        ("renew", Ok(accepted())),
    ]);
    assert!(matches!(
        latest_balance(
            &service,
            &id,
            sample("alice"),
            |_| Ok(false),
            || Err(Problem::Authorization)
        ),
        Err(Problem::Authorization)
    ));
    service.done();
    let service = Fake::new([("credits", Err(Problem::Rate(95)))]);
    assert_eq!(
        latest_balance(&service, &id, sample("alice"), |_| panic!(), || panic!())
            .err()
            .unwrap()
            .report()
            .1,
        95
    );
    service.done();
}

#[test]
fn pending_browser_authorization_binds_a_personal_account_after_the_user_accepts() {
    let service = Fake::new([
        ("begin", Ok(start_ticket())),
        ("poll", Ok(json!({"code":11217}))),
        ("poll", Ok(accepted())),
        ("accounts", Ok(accounts())),
        ("credits", Ok(points())),
    ]);
    let visits = Cell::new(0);
    let id = account_slot("alice");
    let approved = authorize(
        &service,
        "  历史账号  ".into(),
        Some(&id),
        |_| Ok(()),
        |url| {
            assert_eq!(url.host_str(), Some("www.codebuddy.cn"));
            visits.set(visits.get() + 1);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(visits.get(), 1);
    assert_eq!(approved.result.slot, id);
    assert_eq!(approved.result.label, "历史账号");
    assert_eq!(
        approved.result.snapshot.credits.as_ref().unwrap().remaining,
        37.5
    );
    service.done();
    let (tx, events) = mpsc::sync_channel(1);
    let (alive, _stop) = mpsc::channel();
    let mut ui = Connect {
        events,
        _alive: alive,
        done: false,
    };
    assert!(ui.poll_with(|_, _| panic!()).is_none());
    tx.send(Ok(approved)).unwrap();
    let accepted = ui
        .poll_with(|slot, s| {
            assert!(s.matches(slot));
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(accepted.slot, id);
    assert!(ui.poll_with(|_, _| panic!()).is_none());
}

#[test]
fn cancel_while_waiting_or_choose_another_personal_account_never_reaches_the_balance() {
    let service = Fake::new([("begin", Ok(start_ticket()))]);
    let cancelled = authorize(
        &service,
        String::new(),
        None,
        |d| {
            if d.is_zero() {
                Ok(())
            } else {
                Err(Problem::Other(CANCELLED))
            }
        },
        |_| Ok(()),
    );
    assert!(matches!(cancelled, Err(Problem::Other(CANCELLED))));
    service.done();
    let service = Fake::new([
        ("begin", Ok(start_ticket())),
        ("poll", Ok(accepted())),
        ("accounts", Ok(accounts())),
    ]);
    assert!(authorize(
        &service,
        String::new(),
        Some(&account_slot("bob")),
        |_| Ok(()),
        |_| Ok(())
    )
    .is_err());
    service.done();
    let ambiguous = json!({"data":{"accounts":[{"uid":"alice"},{"uid":"bob"}]}});
    assert!(personal_account(&ambiguous, None, "").is_err());
    assert!(personal_account(&ambiguous, Some(&account_slot("bob")), "alice").is_err());
    assert_eq!(
        personal_account(&ambiguous, None, "alice").unwrap(),
        "alice"
    );
    assert_eq!(
        personal_account(&ambiguous, Some(&account_slot("bob")), "").unwrap(),
        "bob"
    );
    assert!(personal_account(&accounts(), Some(&account_slot("corp")), "").is_err());
}
