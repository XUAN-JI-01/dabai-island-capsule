//! Local salary estimates. The bundled arithmetic uses the same shifts and pay cycles as Daozai Live Pay 1.1.1.
use crate::{
    app::{App, PAYROLL_PAGE},
    paint::{Card, H},
    theme::{self, W},
};
use chrono::Local;
use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;

pub(crate) const ACCENT: Color32 = Color32::from_rgb(111, 219, 162);
const SOURCE: &str = include_str!("../assets/payroll-calculation.js");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Break {
    from: String,
    to: String,
    paid: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub monthly: f64,
    start: String,
    end: String,
    days: [bool; 7],
    breaks: Vec<Break>,
    custom: bool,
    from: u8,
    to: u8,
    payday: u8,
    pin: bool,
    display: u8,
    remind: bool,
    last_notice: String,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            monthly: 0.0,
            start: "09:00".into(),
            end: "18:00".into(),
            days: [true, true, true, true, true, false, false],
            breaks: vec![Break {
                from: "12:00".into(),
                to: "13:30".into(),
                paid: false,
            }],
            custom: false,
            from: 16,
            to: 15,
            payday: 0,
            pin: false,
            display: 0,
            remind: true,
            last_notice: String::new(),
        }
    }
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Summary {
    phase: String,
    summary: String,
    seconds: i64,
    earned: f64,
    daily: f64,
    rate: f64,
    active: bool,
    shift_start: i64,
    shift_end: i64,
    next_start: i64,
    next_boundary: i64,
    shifts_per_cycle: u8,
    payday: Option<Payday>,
    notice: Option<PayNotice>,
}
#[derive(Deserialize)]
struct Payday {
    countdown: String,
}
#[derive(Deserialize)]
struct PayNotice {
    id: String,
}
impl Preferences {
    fn calculate(&self, now: i64, offset: i32) -> Result<Summary, String> {
        let days = self
            .days
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(i, _)| (i + 1).to_string())
            .collect::<Vec<_>>()
            .join(",");
        let breaks = self
            .breaks
            .iter()
            .take(4)
            .map(|b| json!({"from":b.from,"to":b.to,"paid":b.paid.to_string()}))
            .collect::<Vec<_>>();
        let input = json!({"settings":{"salary":self.monthly.clamp(0.0,10_000_000.0),"days":days,"start":self.start,"end":self.end,
            "breaks":serde_json::to_string(&breaks).map_err(|e|e.to_string())?,"payroll_cycle":if self.custom{"custom"}else{"month"},
            "cycle_start":self.from.clamp(1,31),"cycle_end":self.to.clamp(1,31),"payday":self.payday.min(31)},
            "storage":{"last_notice":self.last_notice},"now":now*1000,"tz":{"offset_minutes":offset}});
        let runtime = rquickjs::Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_memory_limit(2 * 1024 * 1024);
        let ctx = rquickjs::Context::full(&runtime).map_err(|e| e.to_string())?;
        let raw = ctx
            .with(|js| -> rquickjs::Result<String> {
                js.globals().set("payInput", input.to_string())?;
                js.eval::<(), _>(SOURCE)?;
                js.eval("JSON.stringify(computeState(JSON.parse(payInput)))")
            })
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }
}
fn money(amount: f64) -> String {
    let formatted = format!("{amount:.2}");
    let (whole, cents) = formatted.split_once('.').unwrap_or((&formatted, "00"));
    let mut out = String::with_capacity(formatted.len() + whole.len() / 3);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 { out.push(','); }
        out.push(digit);
    }
    format!("{out}.{cents}")
}
impl Summary {
    fn earned_at(&self, now: i64) -> f64 {
        let grows = matches!(self.phase.as_str(), "working" | "paid-break");
        let elapsed = if grows {
            (now.min(self.next_boundary) - self.seconds).max(0)
        } else {
            0
        };
        (self.earned + self.rate * elapsed as f64).clamp(0.0, self.daily.max(0.0))
    }
    fn state_name(&self) -> &str {
        match self.phase.as_str() {
            "working" => "上班中",
            "paid-break" => "带薪休息",
            "unpaid-break" => "休息中",
            "before" => "尚未上班",
            "day-off" => "休息日",
            "done" => "已下班",
            _ => "未设置",
        }
    }
    fn countdown(&self, now: i64) -> String {
        let seconds = (if self.active {
            self.shift_end
        } else {
            self.next_start
        } - now)
            .max(0);
        if seconds >= 86400 {
            format!(
                "{}天 {:02}:{:02}",
                seconds / 86400,
                (seconds / 3600) % 24,
                (seconds / 60) % 60
            )
        } else {
            format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                (seconds / 60) % 60,
                seconds % 60
            )
        }
    }
}
#[derive(Default)]
pub(crate) struct Cache {
    prefs: Option<Preferences>,
    value: Summary,
    offset: i32,
    checked: i64,
    valid_until: i64,
}
impl Cache {
    fn refresh(&mut self, p: &Preferences, now: i64, offset: i32) {
        if self.prefs.as_ref() == Some(p)
            && self.offset == offset
            && now >= self.checked
            && now < self.valid_until
        {
            return;
        }
        self.value = p.calculate(now, offset).unwrap_or_else(|_| Summary {
            summary: "无法计算，请检查工作时间。".into(),
            ..Default::default()
        });
        self.prefs = Some(p.clone());
        self.offset = offset;
        self.checked = now;
        // Amount and countdown interpolate between boundaries. No interpreter runs during ordinary frames.
        self.valid_until = if self.value.next_boundary > now {
            self.value.next_boundary.min(now + 3600)
        } else {
            now + 3600
        };
    }
}
impl App {
    pub(crate) fn payroll_pinned(&self) -> bool {
        self.module_on(PAYROLL_PAGE)
            && self.settings.dabai.payroll.pin
            && !self.settings.minimal
            && self.notification_bell().is_none()
            && (self.settings.dabai.payroll.monthly > 0.0
                || self.settings.dabai.payroll.display == 3
                    && self.settings.dabai.payroll.payday > 0)
    }
    pub(crate) fn tick_payroll(&mut self, ctx: &egui::Context) {
        let p = &self.settings.dabai.payroll;
        let visible = self.module_on(PAYROLL_PAGE)
            && self.open
            && self.page() == PAYROLL_PAGE
            && self.desk.view == crate::capsule_desk::View::Original;
        let pinned = self.payroll_pinned() && !self.open;
        if !self.module_on(PAYROLL_PAGE) || !(visible || pinned || p.remind && p.monthly > 0.0) {
            return;
        }
        let local = Local::now();
        let now = local.timestamp();
        self.payroll
            .refresh(p, now, local.offset().local_minus_utc() / 60);
        let delay = if (visible || pinned) && self.payroll.value.summary.is_empty() {
            1
        } else {
            (self.payroll.valid_until - now).max(1) as u64
        };
        ctx.request_repaint_after(Duration::from_secs(delay));
        if let Some(note) = self.payroll.value.notice.take() {
            if p.remind && p.last_notice != note.id {
                self.settings.dabai.payroll.last_notice = note.id;
                self.settings.save();
                if self.settings.notifications {
                    self.alert("下班啦", "今天的班次已结束", PAYROLL_PAGE, false);
                }
            }
        }
    }
    fn payroll_pin_text(&self) -> String {
        let now = Local::now().timestamp();
        let s = &self.payroll.value;
        if self.settings.dabai.payroll.display == 3 {
            return s
                .payday
                .as_ref()
                .map(|d| d.countdown.clone())
                .unwrap_or_else(|| "发薪日待设".into());
        }
        if !s.summary.is_empty() {
            return "待设置".into();
        }
        match self.settings.dabai.payroll.display {
            1 => s.countdown(now),
            2 if now.div_euclid(8) % 2 == 1 => s.countdown(now),
            _ => format!("¥{}", money(s.earned_at(now))),
        }
    }
    pub(crate) fn payroll_pin_width(&self, ctx: &egui::Context) -> f32 {
        ctx.fonts(|f| {
            f.layout_no_wrap(
                self.payroll_pin_text(),
                theme::font(theme::size::RESIDENT_VALUE, W::Semibold),
                theme::WHITE,
            )
            .size()
            .x
            .ceil()
                + 19.0
        })
    }
    pub(crate) fn payroll_bar(&mut self, c: &Card, x: f32, width: f32) {
        let left = x - width / 2.0;
        crate::desk_ui::icon(c, "coins", left, 8.0, 14.0, ACCENT);
        c.resident_value(
            left + 18.0,
            15.0,
            &self.payroll_pin_text(),
            theme::WHITE,
            H::Left,
        );
        if c.hit(left, 1.0, width, 28.0, "payroll-pin")
            .on_hover_text("实时工资")
            .clicked()
        {
            self.show_page(PAYROLL_PAGE);
        }
    }
    pub(crate) fn payroll_side(&mut self, c: &Card, x: f32, y: f32) {
        crate::desk_ui::icon(c, "coins", x - 6.0, y - 14.0, 12.0, ACCENT);
        let text = self.payroll_pin_text();
        let size = (10.0 * 32.0 / c.text_w(&text, 10.0, W::Semibold).max(1.0)).min(10.0);
        c.centered_text(
            x,
            y + 6.0,
            &text,
            size,
            W::Semibold,
            theme::WHITE,
            H::Center,
        );
        if c.hit(x - 17.0, y - 17.0, 34.0, 34.0, "side-payroll")
            .on_hover_text(&text)
            .clicked()
        {
            self.show_page(PAYROLL_PAGE);
        }
    }
    pub(crate) fn payroll_page(&mut self, c: &Card) {
        let s = &self.payroll.value;
        if !s.summary.is_empty() || s.phase.is_empty() {
            c.centered_text(
                44.0,
                61.0,
                "按工作时间估算今日收入",
                16.0,
                W::Semibold,
                theme::WHITE,
                H::Left,
            );
            c.centered_text(
                44.0,
                87.0,
                if s.summary.is_empty() {
                    "填写月薪与作息后开始计算。"
                } else {
                    &s.summary
                },
                11.0,
                W::Regular,
                theme::GRAY,
                H::Left,
            );
            let (button, b) = crate::paint::capsule(
                c,
                44.0,
                109.0,
                87.0,
                24.0,
                "payroll-config",
                theme::BTN,
                theme::BTN_HOVER,
            );
            b.centered_text(
                87.5,
                121.0,
                "设置工资",
                11.0,
                W::Semibold,
                ACCENT,
                H::Center,
            );
            if button.clicked() {
                self.open_feature_settings(PAYROLL_PAGE);
            }
            return;
        }
        let now = Local::now().timestamp();
        let amount = format!("¥ {}", money(s.earned_at(now)));
        c.centered_text(
            44.0,
            54.0,
            "今日已赚",
            11.0,
            W::Regular,
            theme::GRAY,
            H::Left,
        );
        c.centered_text(
            44.0,
            82.0,
            &amount,
            if amount.len() > 12 { 22.0 } else { 28.0 },
            W::Semibold,
            ACCENT,
            H::Left,
        );
        c.centered_text(
            373.0,
            54.0,
            s.state_name(),
            11.0,
            W::Semibold,
            ACCENT,
            H::Right,
        );
        let progress = if s.shift_end > s.shift_start && s.phase != "day-off" {
            ((now - s.shift_start) as f32 / (s.shift_end - s.shift_start) as f32).clamp(0., 1.)
        } else {
            0.
        };
        c.fill(44.0, 108.0, 329.0, 4.0, 2.0, theme::TRACK);
        if progress > 0.0 {
            c.fill(44.0, 108.0, 329.0 * progress, 4.0, 2.0, ACCENT);
        }
        c.centered_text(
            44.0,
            130.0,
            if s.active {
                "距离下班"
            } else {
                "距离上班"
            },
            10.5,
            W::Regular,
            theme::GRAY,
            H::Left,
        );
        c.centered_text(
            44.0,
            148.0,
            &s.countdown(now),
            12.0,
            W::Semibold,
            theme::WHITE,
            H::Left,
        );
        let (label, value) = s
            .payday
            .as_ref()
            .map(|d| ("发薪日", d.countdown.clone()))
            .unwrap_or_else(|| ("周期工作日", format!("{} 天", s.shifts_per_cycle)));
        c.centered_text(373.0, 130.0, label, 10.5, W::Regular, theme::GRAY, H::Right);
        c.centered_text(
            373.0,
            148.0,
            &value,
            12.0,
            W::Semibold,
            theme::WHITE,
            H::Right,
        );
    }
    pub(crate) fn payroll_settings(&mut self, ui: &mut egui::Ui) {
        use crate::extras::{settings_card, settings_label};
        let p = &mut self.settings.dabai.payroll;
        let before = p.clone();
        settings_label(ui, "薪资与排班");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("月薪");
                ui.add(
                    egui::DragValue::new(&mut p.monthly)
                        .range(0.0..=10_000_000.0)
                        .fixed_decimals(2)
                        .speed(50.0)
                        .prefix("¥ "),
                );
            });
            ui.horizontal(|ui| {
                ui.label("工作时间");
                clock(ui, &mut p.start);
                ui.label("至");
                clock(ui, &mut p.end);
            });
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["一", "二", "三", "四", "五", "六", "日"]
                    .iter()
                    .enumerate()
                {
                    if ui.selectable_label(p.days[i], *name).clicked() {
                        p.days[i] = !p.days[i];
                    }
                }
            });
            let mut remove = None;
            for (i, b) in p.breaks.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        clock(ui, &mut b.from);
                        ui.label("至");
                        clock(ui, &mut b.to);
                        ui.checkbox(&mut b.paid, "计薪");
                        if ui.small_button("移除").clicked() {
                            remove = Some(i);
                        }
                    })
                });
            }
            if let Some(i) = remove {
                p.breaks.remove(i);
            }
            if p.breaks.len() < 4 && ui.small_button("＋ 休息时段").clicked() {
                p.breaks.push(Break {
                    from: "12:00".into(),
                    to: "13:00".into(),
                    paid: false,
                });
            }
            ui.checkbox(&mut p.custom, "自定义计薪周期");
            if p.custom {
                ui.horizontal(|ui| {
                    ui.label("每月");
                    ui.add(egui::DragValue::new(&mut p.from).range(1..=31));
                    ui.label("日至");
                    ui.add(egui::DragValue::new(&mut p.to).range(1..=31));
                    ui.label("日");
                });
            }
            ui.horizontal(|ui| {
                ui.label("发薪日");
                ui.add(egui::DragValue::new(&mut p.payday).range(0..=31));
                ui.weak("0 为关闭");
            });
        });
        settings_label(ui, "显示与提醒");
        settings_card(ui, |ui| {
            ui.checkbox(&mut p.pin, "在胶囊常驻");
            if p.pin {
                ui.horizontal_wrapped(|ui| {
                    for (value, name) in [
                        (0, "已赚金额"),
                        (1, "上下班倒计时"),
                        (2, "轮换"),
                        (3, "发薪日"),
                    ] {
                        ui.selectable_value(&mut p.display, value, name);
                    }
                });
            }
            ui.checkbox(&mut p.remind, "下班时提醒一次");
        });
        if p.monthly > 0.0 {
            let local = Local::now();
            self.payroll
                .refresh(p, local.timestamp(), local.offset().local_minus_utc() / 60);
            if !self.payroll.value.summary.is_empty() {
                ui.label(&self.payroll.value.summary);
            }
        }
        if before != *p {
            self.settings.save();
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn time(s: &str) -> i64 { chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp() }
    #[test]
    fn payroll_working_breaks_and_clock_boundaries() {
        let mut p=Preferences{monthly:21000.,..Default::default()};
        let now=time("2026-11-23T10:00:00Z");
        let start=p.calculate(now,0).unwrap();
        assert_eq!((start.phase.as_str(),start.shifts_per_cycle),("working",21));
        assert!((start.daily-1000.).abs()<0.001);
        assert!((start.earned_at(now+3600)-start.earned-start.rate*3600.).abs()<0.01);
        let lunch=time("2026-11-23T12:45:00Z");
        let pause=p.calculate(lunch,0).unwrap();
        assert_eq!(pause.phase,"unpaid-break");
        assert_eq!(pause.earned_at(lunch+600),pause.earned);
        p.breaks[0].paid=true;
        let paid=p.calculate(lunch,0).unwrap();
        assert_eq!(paid.phase,"paid-break");
        assert!(paid.earned_at(lunch+600)>paid.earned);
        let done=p.calculate(time("2026-11-23T18:00:30Z"),0).unwrap();
        assert_eq!(done.earned_at(done.seconds),done.daily);
        p.last_notice=done.notice.unwrap().id;
        assert!(p.calculate(time("2026-11-23T18:01:00Z"),0).unwrap().notice.is_none());
        let off=p.calculate(time("2026-11-22T10:00:00Z"),0).unwrap();
        assert_eq!((off.phase.as_str(),off.earned),("day-off",0.));
        assert_eq!(money(2335.5),"2,335.50");assert_eq!(money(0.),"0.00");
    }
    #[test]
    fn payroll_overnight_short_month_payday_and_invalid_settings() {
        let mut p=Preferences{monthly:15500.,start:"22:00".into(),end:"06:00".into(),breaks:vec![],
            custom:true,from:16,to:15,payday:31,..Default::default()};
        let now=time("2027-02-26T18:00:00Z"); // Local Saturday 02:00 in Friday's night shift.
        let night=p.calculate(now,480).unwrap();
        assert_eq!(night.phase,"working");assert!(night.shifts_per_cycle>0);
        assert!((night.earned-night.daily/2.).abs()<0.01);
        assert_eq!(night.payday.unwrap().countdown,"还有 1 天");
        let short=p.calculate(time("2027-02-28T08:00:00Z"),480).unwrap();
        assert_eq!(short.payday.unwrap().countdown,"今天发薪");
        p.end=p.start.clone();
        assert_eq!(p.calculate(now,480).unwrap().phase,"invalid");
        assert_eq!(Preferences::default().calculate(now,0).unwrap().phase,"setup");
    }
}
fn clock(ui: &mut egui::Ui, s: &mut String) {
    ui.add(
        egui::TextEdit::singleline(s)
            .hint_text("HH:MM")
            .char_limit(5)
            .desired_width(47.0),
    );
}
