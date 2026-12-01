//! Compact system controls. Device work is scheduled by visible, interactive frames only.
use crate::{
    app::{App, Cmd, Env},
    display_layout::Display,
    paint::{Card, H},
    theme::{self, W},
};
use eframe::egui::{self, Color32, WidgetInfo, WidgetType};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[cfg(windows)]
#[path = "control_page/clash.rs"]
mod clash;
#[cfg(windows)]
#[path = "control_page/windows.rs"]
mod native;
#[cfg(not(windows))]
mod native {
    use super::*;
    pub(super) fn radios() -> [RadioState; 2] {
        [RadioState::Missing; 2]
    }
    pub(super) fn permission() {}
    pub(super) fn set_radio(_: (), _: usize, _: bool) -> Result<(), &'static str> {
        Err("请在 Windows 上使用无线电控制")
    }
    pub(super) fn brightness(_: &Screen, _: Option<u8>) -> Reading<Option<u8>> {
        Reading::new(None)
    }
}
#[cfg(not(windows))]
mod clash {
    use super::*;
    pub(super) fn inspect(_: Option<Mode>) -> Reading<Proxy> {
        Reading::new(Proxy::Absent)
    }
}

const ACCENT: Color32 = Color32::from_rgb(109, 194, 247);
const RADIO_POLL: Duration = Duration::from_secs(12);
const BRIGHTNESS_POLL: Duration = Duration::from_secs(25);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Screen {
    id: String,
    center: (i32, i32),
    single: bool,
}
impl Screen {
    fn from_display(display: &Display, single: bool) -> Self {
        let b = display.bounds;
        Self {
            id: display.id.clone(),
            center: (b.left + (b.right - b.left) / 2, b.top + (b.bottom - b.top) / 2),
            single,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum RadioState {
    #[default]
    Pending,
    On,
    Off,
    Mixed,
    Locked,
    Missing,
    Unknown,
}
impl RadioState {
    fn target(self) -> Option<bool> {
        match self {
            Self::On => Some(false),
            Self::Off | Self::Mixed => Some(true),
            _ => None,
        }
    }
    fn text(self) -> &'static str {
        match self {
            Self::Pending => "读取中",
            Self::On => "开启",
            Self::Off => "关闭",
            Self::Mixed => "部分开启",
            Self::Locked => "硬件锁定",
            Self::Missing => "无设备",
            Self::Unknown => "不可用",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Rule,
    Global,
    Direct,
}
impl Mode {
    fn label(self) -> &'static str {
        match self {
            Self::Rule => "规则",
            Self::Global => "全局",
            Self::Direct => "直连",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Proxy {
    #[default]
    Absent,
    Offline,
    Mode(Mode),
}

struct Reading<T> {
    value: T,
    error: Option<&'static str>,
}
impl<T> Reading<T> {
    fn new(value: T) -> Self {
        Self { value, error: None }
    }
}

/// Each device family owns one single-flight job. A slow monitor cannot block radio switches.
struct Worker<T> {
    value: T,
    task: Option<Receiver<Reading<T>>>,
    completed: Option<Instant>,
    error: Option<&'static str>,
    writing: bool,
}
impl<T: Default> Default for Worker<T> {
    fn default() -> Self {
        Self {
            value: T::default(),
            task: None,
            completed: None,
            error: None,
            writing: false,
        }
    }
}
impl<T: Send + 'static> Worker<T> {
    fn due(&self, interval: Duration) -> bool {
        self.task.is_none() && self.completed.is_none_or(|at| at.elapsed() >= interval)
    }
    fn run(&mut self, ctx: &egui::Context, writing: bool, work: impl FnOnce() -> Reading<T> + Send + 'static) {
        if self.writing || (self.task.is_some() && !writing) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.writing = writing;
        self.task = Some(rx);
        if std::thread::Builder::new()
            .name("island-control".into())
            .spawn(move || {
                let _ = tx.send(work());
                ctx.request_repaint();
            })
            .is_err()
        {
            self.task = None;
            self.writing = false;
            self.completed = Some(Instant::now());
            self.error = Some("系统正忙，请稍后再试");
        }
    }
    fn collect(&mut self) {
        let Some(rx) = &self.task else { return };
        match rx.try_recv() {
            Ok(report) => {
                self.value = report.value;
                self.error = report.error;
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.error = Some("暂时无法读取系统状态"),
        }
        self.task = None;
        self.writing = false;
        self.completed = Some(Instant::now());
    }
}

#[derive(Default)]
pub(crate) struct State {
    radios: Worker<[RadioState; 2]>,
    brightness: Worker<Option<u8>>,
    proxy: Worker<Proxy>,
    screen: Option<Screen>,
    switching_radio: Option<usize>,
    slider_preview: [Option<u8>; 2],
    #[cfg(test)]
    fixture: bool,
}
impl State {
    #[cfg(test)]
    pub(crate) fn preview(wlan: bool, bluetooth: bool, brightness: u8, clash: bool) -> Self {
        let mut s = Self {
            fixture: true,
            ..Self::default()
        };
        s.radios.value = [wlan, bluetooth].map(|on| if on { RadioState::On } else { RadioState::Off });
        s.brightness.value = Some(brightness.min(100));
        s.brightness.completed = Some(Instant::now());
        s.proxy.value = if clash {
            Proxy::Mode(Mode::Rule)
        } else {
            Proxy::Absent
        };
        s
    }
    fn refresh(&mut self, ctx: &egui::Context, screen: Option<Screen>) {
        #[cfg(test)]
        if self.fixture {
            return;
        }
        self.radios.collect();
        if !self.radios.writing {
            self.switching_radio = None;
        }
        self.brightness.collect();
        self.proxy.collect();
        if self.screen != screen {
            // Dropping the receiver prevents the previous screen's result from being applied here.
            self.brightness = Worker::default();
            self.slider_preview[1] = None;
            self.screen = screen;
        }
        if self.radios.due(RADIO_POLL) {
            self.radios.run(ctx, false, || Reading::new(native::radios()));
        }
        if self.brightness.due(BRIGHTNESS_POLL) {
            if let Some(screen) = self.screen.clone() {
                self.brightness
                    .run(ctx, false, move || native::brightness(&screen, None));
            } else {
                self.brightness.completed = Some(Instant::now());
            }
        }
        if self.proxy.due(RADIO_POLL) {
            self.proxy.run(ctx, false, || clash::inspect(None));
        }
        ctx.request_repaint_after(RADIO_POLL);
    }
    fn radio(&mut self, ctx: &egui::Context, index: usize, on: bool) {
        #[cfg(test)]
        if self.fixture {
            self.radios.value[index] = if on { RadioState::On } else { RadioState::Off };
            return;
        }
        let permission = native::permission();
        self.switching_radio = Some(index);
        self.radios.run(ctx, true, move || {
            let mut error = native::set_radio(permission, index, on).err();
            let mut actual = native::radios();
            let desired = if on { RadioState::On } else { RadioState::Off };
            if error.is_none() && actual[index] != desired {
                // Hardware and policy can override an accepted async request. Confirm the observed state.
                for _ in 0..3 {
                    std::thread::sleep(Duration::from_millis(120));
                    actual = native::radios();
                    if actual[index] == desired {
                        break;
                    }
                }
                if actual[index] != desired {
                    error = Some("设备未确认切换，请检查硬件开关或系统设置");
                }
            }
            Reading { value: actual, error }
        });
    }
    fn set_brightness(&mut self, ctx: &egui::Context, value: u8) {
        #[cfg(test)]
        if self.fixture {
            self.brightness.value = Some(value);
            return;
        }
        if let Some(target) = self.screen.clone() {
            self.brightness
                .run(ctx, true, move || native::brightness(&target, Some(value)));
        }
    }
    fn mode(&mut self, ctx: &egui::Context, mode: Mode) {
        #[cfg(test)]
        if self.fixture {
            self.proxy.value = Proxy::Mode(mode);
            return;
        }
        self.proxy.run(ctx, true, move || clash::inspect(Some(mode)));
    }
}

const RADIO_URIS: [&str; 2] = ["ms-settings:network-wifi", "ms-settings:bluetooth"];
const RADIO_LABELS: [&str; 2] = ["WLAN", "蓝牙"];

fn repaint_text(c: &Card, x: f32, y: f32, text: &str, size: f32, weight: W, color: Color32) {
    c.centered_text(x, y, text, size, weight, color, H::Left);
}
fn glyph(c: &Card, key: usize, x: f32, y: f32, color: Color32) {
    match key {
        0 => {
            for (r, min_y) in [(8.0, 0.0), (5.0, 3.0)] {
                let a: Vec<_> = (0..=12)
                    .map(|i| {
                        let t = std::f32::consts::PI * (1.22 + 0.56 * i as f32 / 12.0);
                        (x + r * t.cos(), y + 3.5 + min_y * 0.08 + r * t.sin())
                    })
                    .collect();
                c.path(&a, 1.45, color);
            }
            c.circle(x, y + 3.1, 1.35, color);
        }
        1 => crate::desk_ui::icon(c, "bluetooth", x - 8.0, y - 8.0, 16.0, color),
        2 => {
            c.path(
                &[
                    (x - 6.5, y - 2.5),
                    (x - 3.0, y - 2.5),
                    (x + 0.5, y - 5.6),
                    (x + 0.5, y + 5.6),
                    (x - 3.0, y + 2.5),
                    (x - 6.5, y + 2.5),
                    (x - 6.5, y - 2.5),
                ],
                1.35,
                color,
            );
            c.path(
                &[
                    (x + 3.2, y - 3.6),
                    (x + 4.7, y - 2.0),
                    (x + 5.2, y),
                    (x + 4.7, y + 2.0),
                    (x + 3.2, y + 3.6),
                ],
                1.35,
                color,
            );
        }
        _ => {
            c.ring_centered(x, y, 3.2, 1.35, color);
            for i in 0..8 {
                let (dy, dx) = (std::f32::consts::TAU * i as f32 / 8.0).sin_cos();
                c.seg(
                    (x + dx * 5.1, y + dy * 5.1),
                    (x + dx * 6.8, y + dy * 6.8),
                    1.25,
                    color,
                );
            }
        }
    }
}
fn open_settings(cmds: &mut Vec<Cmd>, uri: &str) {
    cmds.push(Cmd::Open(uri.into()));
}

fn radio_tile(
    c: &Card,
    index: usize,
    state: RadioState,
    pending: Option<usize>,
    cmds: &mut Vec<Cmd>,
) -> Option<bool> {
    let busy = pending.is_some();
    let x = if index == 0 { 35.0 } else { 214.0 };
    let y = 65.0;
    let shape = c.hit(x, y, 134.0, 43.0, ("system-radio", index));
    let settings = c
        .hit(x + 136.0, y, 33.0, 43.0, ("system-radio-settings", index))
        .on_hover_text(format!("打开{}设置", RADIO_LABELS[index]));
    shape.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Button,
            !busy && state.target().is_some(),
            format!("{} {}", RADIO_LABELS[index], state.text()),
        )
    });
    settings
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}设置", RADIO_LABELS[index])));
    let on = state == RadioState::On;
    let fill = if on {
        Color32::from_rgba_unmultiplied(104, 181, 244, if shape.hovered() { 52 } else { 38 })
    } else {
        Color32::from_white_alpha(if shape.hovered() { 26 } else { 15 })
    };
    c.fill(x, y, 169.0, 43.0, 7.0, fill);
    if shape.has_focus() || settings.has_focus() {
        c.stroke(x, y, 169.0, 43.0, 7.0, 1.0, ACCENT);
    }
    let tint = if on { ACCENT } else { theme::GRAY };
    glyph(c, index, x + 17.0, y + 21.0, tint);
    repaint_text(
        c,
        x + 34.0,
        y + 13.4,
        RADIO_LABELS[index],
        12.0,
        W::Semibold,
        theme::WHITE,
    );
    repaint_text(
        c,
        x + 34.0,
        y + 29.2,
        if pending == Some(index) {
            "切换中"
        } else {
            state.text()
        },
        10.5,
        W::Regular,
        tint,
    );
    if state.target().is_some() {
        c.stroke(x + 92.0, y + 14.0, 26.0, 15.0, 7.5, 1.0, tint);
        if on {
            c.fill(x + 92.0, y + 14.0, 26.0, 15.0, 7.5, ACCENT);
        }
        let spot = if on { 13.0 } else { 0.0 };
        c.circle(
            x + 98.5 + spot,
            y + 21.5,
            4.4,
            if on { theme::BLUE_DEEP } else { tint },
        );
    } else {
        c.seg((x + 101.0, y + 21.5), (x + 110.0, y + 21.5), 1.3, theme::DIM);
    }
    c.seg(
        (x + 135.0, y + 10.0),
        (x + 135.0, y + 33.0),
        1.0,
        Color32::from_white_alpha(30),
    );
    c.path(
        &[
            (x + 148.0, y + 17.5),
            (x + 152.0, y + 21.5),
            (x + 148.0, y + 25.5),
        ],
        1.4,
        if settings.hovered() {
            theme::WHITE
        } else {
            theme::GRAY
        },
    );
    if c.live && settings.clicked() {
        open_settings(cmds, RADIO_URIS[index]);
    }
    if c.live && shape.clicked() && !busy {
        state.target()
    } else {
        None
    }
}

fn level(
    c: &Card,
    index: usize,
    cy: f32,
    value: Option<u8>,
    muted: bool,
    busy: bool,
    preview: &mut Option<u8>,
    cmds: &mut Vec<Cmd>,
) -> Option<u8> {
    let name = if index == 0 { "音量" } else { "亮度" };
    let left = 131.0;
    let right = 333.0;
    glyph(
        c,
        index + 2,
        50.0,
        cy,
        if value.is_some() { theme::WHITE } else { theme::DIM },
    );
    repaint_text(c, 65.0, cy, name, 12.0, W::Semibold, theme::WHITE);
    let Some(value) = value else {
        *preview = None;
        let link = c.hit(
            212.0,
            cy - 14.0,
            160.0,
            28.0,
            ("system-unavailable-settings", index),
        );
        link.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("打开{name}设置")));
        let status = if busy {
            "读取中…"
        } else if index == 0 {
            "无音频设备"
        } else {
            "显示器未提供亮度调节"
        };
        c.centered_text(329.0, cy, status, 10.5, W::Regular, theme::GRAY, H::Right);
        crate::desk_ui::icon(c, "arrow-up-right", 345.0, cy - 7.0, 14.0, ACCENT);
        if c.live && link.clicked() {
            open_settings(
                cmds,
                if index == 0 {
                    "ms-settings:sound"
                } else {
                    "ms-settings:display"
                },
            );
        }
        return None;
    };
    let r = c.hit_drag(
        left - 5.0,
        cy - 15.0,
        right - left + 10.0,
        30.0,
        ("system-control-level", index),
    );
    r.widget_info(|| WidgetInfo::slider(!busy, f64::from(value), name));
    let mut commit = None;
    if c.live && !busy {
        if r.is_pointer_button_down_on() || r.drag_stopped() || r.clicked() {
            if let Some(p) = r.interact_pointer_pos() {
                *preview = Some(
                    ((c.to_local(p).x - left) / (right - left) * 100.0)
                        .round()
                        .clamp(0.0, 100.0) as u8,
                );
            }
        }
        if r.drag_stopped() || r.clicked() {
            commit = preview.take();
        }
        if r.has_focus() {
            let next = c.ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowLeft) {
                    Some(value.saturating_sub(2))
                } else if i.key_pressed(egui::Key::ArrowRight) {
                    Some(value.saturating_add(2).min(100))
                } else if i.key_pressed(egui::Key::Home) {
                    Some(0)
                } else if i.key_pressed(egui::Key::End) {
                    Some(100)
                } else {
                    None
                }
            });
            if next.is_some() {
                commit = next;
            }
        }
    }
    if !r.is_pointer_button_down_on() && !r.dragged() {
        *preview = None;
    }
    let v = commit.or(*preview).unwrap_or(value);
    let x = left + (right - left) * f32::from(v) / 100.0;
    c.fill(
        left,
        cy - 1.6,
        right - left,
        3.2,
        1.6,
        Color32::from_white_alpha(52),
    );
    if v > 0 {
        c.fill(left, cy - 1.6, x - left, 3.2, 1.6, ACCENT);
    }
    c.circle(x, cy, 5.4, theme::WHITE);
    c.circle(x, cy, if r.hovered() { 3.6 } else { 2.9 }, ACCENT);
    let text = if muted && preview.is_none() && commit.is_none() {
        "静音".into()
    } else {
        format!("{v}%")
    };
    c.tabular_text(375.0, cy, &text, 11.0, W::Semibold, theme::WHITE, H::Right);
    commit
}
impl App {
    pub(crate) fn draw_controls(&mut self, c: &Card, env: &Env, cmds: &mut Vec<Cmd>) {
        let display = crate::display_layout::selected(&self.displays, &self.settings.display_id)
            .map(|d| Screen::from_display(d, self.displays.len() == 1));
        self.dabai.controls.draw(c, env, cmds, display);
    }
}
impl State {
    fn draw(&mut self, c: &Card, env: &Env, cmds: &mut Vec<Cmd>, display: Option<Screen>) {
        let ctx = c.ui.ctx();
        let state = self;
        if c.live && !env.recording {
            state.refresh(ctx, display);
        }
        repaint_text(c, 35.0, 47.0, "系统控制", 16.0, W::Semibold, theme::WHITE);
        let settings = c
            .hit(310.0, 35.0, 74.0, 23.0, "open-windows-settings")
            .on_hover_text("打开 Windows 设置");
        settings.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Windows 设置"));
        c.centered_text(
            365.0,
            47.0,
            "Windows 设置",
            10.5,
            W::Regular,
            theme::GRAY,
            H::Right,
        );
        crate::desk_ui::icon(
            c,
            "arrow-up-right",
            370.0,
            40.0,
            13.0,
            if settings.hovered() {
                theme::WHITE
            } else {
                theme::GRAY
            },
        );
        if settings.clicked() && c.live {
            open_settings(cmds, "ms-settings:");
        }
        for index in 0..2 {
            if let Some(target) = radio_tile(c, index, state.radios.value[index], state.switching_radio, cmds) {
                state.radio(ctx, index, target);
            }
        }
        if let Some(v) = level(
            c,
            0,
            131.0,
            env.volume.map(|(v, _)| v.min(100) as u8),
            env.volume.is_some_and(|(_, m)| m),
            false,
            &mut state.slider_preview[0],
            cmds,
        ) {
            cmds.push(Cmd::SetVolume(v.into()));
        }
        c.seg((36.0, 150.0), (383.0, 150.0), 1.0, Color32::from_white_alpha(21));
        let brightness_busy =
            state.brightness.writing || (state.brightness.value.is_none() && state.brightness.task.is_some());
        if let Some(v) = level(
            c,
            1,
            170.0,
            state.brightness.value,
            false,
            brightness_busy,
            &mut state.slider_preview[1],
            cmds,
        ) {
            state.set_brightness(ctx, v);
        }
        if state.proxy.value != Proxy::Absent {
            c.seg((36.0, 190.0), (383.0, 190.0), 1.0, Color32::from_white_alpha(21));
            repaint_text(c, 38.0, 209.0, "Clash Verge", 12.0, W::Semibold, theme::WHITE);
            if let Proxy::Mode(current) = state.proxy.value {
                for (i, mode) in [Mode::Rule, Mode::Global, Mode::Direct].into_iter().enumerate() {
                    let x = 222.0 + 54.0 * i as f32;
                    let r = c.hit(x, 197.0, 50.0, 24.0, ("verge-mode", i));
                    r.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::RadioButton,
                            !state.proxy.writing,
                            mode == current,
                            mode.label(),
                        )
                    });
                    c.fill(
                        x,
                        197.0,
                        50.0,
                        24.0,
                        5.0,
                        Color32::from_white_alpha(if current == mode {
                            35
                        } else if r.hovered() {
                            25
                        } else {
                            12
                        }),
                    );
                    c.centered_text(
                        x + 25.0,
                        209.0,
                        mode.label(),
                        11.0,
                        if current == mode { W::Semibold } else { W::Regular },
                        if current == mode { ACCENT } else { theme::GRAY },
                        H::Center,
                    );
                    if c.live && r.clicked() && current != mode && !state.proxy.writing {
                        state.mode(ctx, mode);
                    }
                }
            } else {
                c.centered_text(
                    375.0,
                    209.0,
                    "本机控制器未连接",
                    10.5,
                    W::Regular,
                    theme::GRAY,
                    H::Right,
                );
            }
        }
        if let Some(error) = state
            .radios
            .error
            .or(state.brightness.error)
            .or(state.proxy.error)
        {
            repaint_text(c, 36.0, 232.0, error, 10.0, W::Regular, theme::GRAY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Harness {
        ctx: egui::Context,
        state: State,
        env: Env,
        live: bool,
        t: f64,
    }
    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            theme::load_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            Self {
                ctx,
                state: State::preview(true, false, 64, true),
                env: Env {
                    volume: Some((38, false)),
                    ..Env::default()
                },
                live: true,
                t: 0.0,
            }
        }
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Cmd> {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(419.0, 248.0));
            let mut cmds = Vec::new();
            self.t += 1.0 / 60.0;
            let _ = self.ctx.run(
                egui::RawInput {
                    time: Some(self.t),
                    screen_rect: Some(rect),
                    events,
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let mut c = Card::new(ui, egui::Pos2::ZERO, rect);
                            c.live = self.live;
                            self.state.draw(&c, &self.env, &mut cmds, None);
                        });
                },
            );
            cmds
        }
        fn pointer(&mut self, x: f32, y: f32, pressed: bool) -> Vec<Cmd> {
            let pos = egui::pos2(x, y);
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ])
        }
        fn click(&mut self, x: f32, y: f32) -> Vec<Cmd> {
            assert!(self.pointer(x, y, true).is_empty());
            self.pointer(x, y, false)
        }
    }
    #[test]
    fn v3_controls_card_routes_radio_and_settings_hits_to_distinct_targets() {
        let mut h = Harness::new();
        h.frame(vec![]);
        assert!(h.click(91.0, 88.0).is_empty());
        assert_eq!(h.state.radios.value, [RadioState::Off, RadioState::Off]);
        assert_eq!(h.click(366.0, 87.0), [Cmd::Open("ms-settings:bluetooth".into())]);
        assert_eq!(h.state.radios.value, [RadioState::Off, RadioState::Off]);
        h.click(269.0, 88.0);
        assert_eq!(h.state.radios.value, [RadioState::Off, RadioState::On]);
        h.click(298.0, 208.0);
        assert_eq!(h.state.proxy.value, Proxy::Mode(Mode::Global));
        h.state.proxy.value = Proxy::Absent;
        h.frame(vec![]);
        assert!(h.click(298.0, 208.0).is_empty());
        assert_eq!(h.state.proxy.value, Proxy::Absent);
        assert!(
            h.state.radios.task.is_none() && h.state.brightness.task.is_none() && h.state.proxy.task.is_none()
        );
    }
    #[test]
    fn v3_controls_sliders_commit_on_release_and_do_not_act_on_hidden_cards() {
        let mut h = Harness::new();
        h.frame(vec![]);
        h.pointer(160.0, 131.0, true);
        assert!(h
            .frame(vec![egui::Event::PointerMoved(egui::pos2(232.0, 131.0))])
            .is_empty());
        assert_eq!(h.pointer(232.0, 131.0, false), [Cmd::SetVolume(50)]);
        h.click(333.0, 170.0);
        assert_eq!(h.state.brightness.value, Some(100));
        h.state.brightness.value = None;
        h.frame(vec![]);
        assert_eq!(h.click(345.0, 170.0), [Cmd::Open("ms-settings:display".into())]);
        h.live = false;
        h.frame(vec![]);
        assert!(h.click(90.0, 88.0).is_empty());
        assert_eq!(h.state.radios.value[0], RadioState::On);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "optional read-only Windows device probe"]
    fn v3_controls_readonly_device_probe() {
        let radios = native::radios();
        let screens = crate::display_layout::connected();
        let brightness = crate::display_layout::selected(&screens, "")
            .and_then(|d| native::brightness(&Screen::from_display(d, screens.len() == 1), None).value);
        let proxy = clash::inspect(None).value;
        eprintln!(
            "WLAN {:?}, Bluetooth {:?}, brightness available {}, Clash {:?}",
            radios[0],
            radios[1],
            brightness.is_some(),
            proxy
        );
        assert_ne!(radios[0], RadioState::Pending);
        assert_ne!(radios[1], RadioState::Pending);
        assert!(brightness.is_none_or(|v| v <= 100));
    }
}
