//! Read-only client for the documented Codex app-server stdio protocol.
use super::{Account, Config, Provider, Snapshot, Window};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

pub(super) fn profile(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        return Some(path.to_owned());
    }
    if path.file_name()?.eq_ignore_ascii_case("auth.json") {
        return path.parent().filter(|p| p.is_dir()).map(Path::to_owned);
    }
    None
}

impl Config {
    pub(super) fn add_codex_profile(&mut self, path: PathBuf, alias: String) -> Result<(), String> {
        let home = profile(&path).ok_or("请选择 Codex 配置目录或该目录中的 auth.json")?;
        let normalized = std::fs::canonicalize(&home).map_err(|_| "无法打开此 Codex 配置目录")?;
        let same = self.accounts.iter().any(|account| {
            account.provider == Provider::Codex
                && profile(&account.source)
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .as_ref()
                    == Some(&normalized)
        });
        if same {
            return Ok(());
        }
        let next = self
            .accounts
            .iter()
            .filter(|a| a.provider == Provider::Codex)
            .count()
            + 1;
        let alias = if alias.trim().is_empty() {
            format!("Codex · 本机 {next}")
        } else {
            alias.trim().into()
        };
        let id = format!(
            "Codex-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let pinned = self.accounts.is_empty();
        if pinned {
            self.selected = id.clone();
        }
        self.accounts.push(Account {
            id,
            provider: Provider::Codex,
            alias,
            source: normalized.join("auth.json"),
            slot: None,
            enabled: true,
            pinned,
        });
        Ok(())
    }
}

fn executable() -> Option<PathBuf> {
    let search = std::env::var_os("PATH")?;
    let name = if cfg!(windows) { "codex.exe" } else { "codex" };
    let path = std::env::split_paths(&search)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|path| path.is_file());
    if path.is_some() || !cfg!(windows) {
        return path;
    }
    // npm's Windows shim launches the platform executable shipped alongside @openai/codex.
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let triple = if arch == "arm64" {
        "aarch64-pc-windows-msvc"
    } else {
        "x86_64-pc-windows-msvc"
    };
    std::env::split_paths(&search)
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| {
            let package = dir.join("node_modules/@openai/codex");
            let rel = format!("vendor/{triple}/codex/{name}");
            [
                package.join(&rel),
                package
                    .join(format!("node_modules/@openai/codex-win32-{arch}"))
                    .join(&rel),
            ]
            .into_iter()
            .find(|p| p.is_file())
        })
}

fn window(data: &Value) -> Option<Window> {
    let used = data
        .get("usedPercent")?
        .as_f64()
        .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))?;
    let seconds = data
        .get("windowDurationMins")
        .and_then(Value::as_i64)
        .filter(|n| *n > 0)
        .and_then(|n| n.checked_mul(60));
    Some(Window {
        label: super::cadence(seconds),
        seconds,
        remaining: (100.0 - used) as f32,
        reset: data
            .get("resetsAt")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0),
        amount: None,
    })
}

fn snapshot(response: &Value) -> Result<Snapshot, String> {
    let limits = response
        .pointer("/rateLimitsByLimitId/codex")
        .filter(|v| v.is_object())
        .or_else(|| response.get("rateLimits"))
        .ok_or("Codex 暂未返回额度")?;
    let windows: Vec<_> = ["primary", "secondary"]
        .iter()
        .filter_map(|key| window(&limits[*key]))
        .collect();
    if windows.is_empty() {
        return Err("此 Codex 账号暂未返回套餐额度".into());
    }
    Ok(Snapshot {
        windows,
        plan: limits["planType"].as_str().unwrap_or_default().to_owned(),
        at: chrono::Utc::now().timestamp(),
        ..Default::default()
    })
}

fn reply(reader: &mut impl BufRead, id: u8) -> Result<Value, String> {
    const LIMIT: usize = 1024 * 1024;
    let mut remaining = LIMIT;
    let mut line = Vec::new();
    while remaining > 0 {
        line.clear();
        let n = reader
            .take((remaining + 1) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| "读取 Codex 响应失败")?;
        if n == 0 || n > remaining {
            break;
        }
        remaining -= n;
        let event: Value = serde_json::from_slice(&line).map_err(|_| "Codex 返回了无效的响应")?;
        if event["id"].as_u64() == Some(id.into()) {
            if event.get("error").is_some() {
                return Err("请在 Codex 中确认账号已登录，再刷新额度".into());
            }
            return event
                .get("result")
                .cloned()
                .ok_or_else(|| "Codex 响应缺少结果".into());
        }
    }
    Err("Codex 额度响应超出限制或已中断".into())
}

fn rpc(mut writer: impl Write, reader: &mut impl BufRead) -> Result<Snapshot, String> {
    let mut send = |message: Value| -> Result<(), String> {
        serde_json::to_writer(&mut writer, &message).map_err(|_| "连接 Codex 失败")?;
        writer
            .write_all(b"\n")
            .and_then(|_| writer.flush())
            .map_err(|_| "连接 Codex 失败".into())
    };
    send(
        json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"dabai_island","title":"大白的岛","version":env!("CARGO_PKG_VERSION")}}}),
    )?;
    reply(reader, 1)?;
    send(json!({"method":"initialized"}))?;
    send(json!({"id":2,"method":"account/rateLimits/read"}))?;
    snapshot(&reply(reader, 2)?)
}

pub(super) fn fetch(account: &Account) -> Result<Snapshot, (String, u64)> {
    let home = profile(&account.source)
        .ok_or_else(|| ("请选取该账号的 Codex 配置目录或其中的 auth.json".into(), 0))?;
    let binary =
        executable().ok_or_else(|| ("请安装或启动官方 Codex CLI，然后刷新额度".into(), 0))?;
    let mut command = Command::new(binary);
    command
        .arg("app-server")
        .env("CODEX_HOME", &home)
        .current_dir(&home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    let mut child = command
        .spawn()
        .map_err(|_| ("无法启动官方 Codex CLI".into(), 30))?;
    let input = child.stdin.take().expect("piped stdin");
    let output = child.stdout.take().expect("piped stdout");
    let (send, receive) = mpsc::sync_channel(1);
    let reader = std::thread::Builder::new()
        .name("codex-usage".into())
        .spawn(move || {
            let _ = send.send(rpc(input, &mut BufReader::new(output)));
        });
    let result = match reader {
        Ok(_) => receive
            .recv_timeout(Duration::from_secs(12))
            .unwrap_or_else(|_| Err("Codex 额度查询未完成，请稍后刷新".into())),
        Err(_) => Err("无法启动 Codex 额度读取任务".into()),
    };
    // A short-lived stdio server is ours; leave existing Codex processes alone.
    let _ = child.kill();
    let _ = child.wait();
    result.map_err(|message| (message, 30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_only_initialization_and_the_usage_request() {
        let transcript = concat!(
            "{\"id\":1,\"result\":{}}\n",
            "{\"method\":\"account/updated\",\"params\":{}}\n",
            "{\"id\":2,\"result\":{\"rateLimits\":{\"primary\":null},\"rateLimitsByLimitId\":{\"codex\":{\"planType\":\"plus\",\"secondary\":{\"usedPercent\":38,\"windowDurationMins\":10080,\"resetsAt\":1970000000}}}}}\n",
        );
        let mut writes = Vec::new();
        let data = rpc(&mut writes, &mut std::io::Cursor::new(transcript)).unwrap();
        assert_eq!(
            (
                data.plan.as_str(),
                data.windows[0].remaining,
                data.windows[0].seconds
            ),
            ("plus", 62.0, Some(604800))
        );
        let messages: Vec<Value> = String::from_utf8(writes)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(
            messages
                .iter()
                .filter_map(|v| v["method"].as_str())
                .collect::<Vec<_>>(),
            ["initialize", "initialized", "account/rateLimits/read"]
        );
        assert!(messages[2].get("params").is_none());
        assert!(snapshot(&json!({"rateLimits":{"primary":{"usedPercent":175}}})).is_err());
    }
}
