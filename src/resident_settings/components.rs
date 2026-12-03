use super::*;
pub(super) struct Samples {
    pub accounts: usize,
    pub wireless: f32,
    performance: bool,
    clock_text: String,
    clock_visible: bool,
    day: Option<ResidentDay>,
}
impl Samples {
    pub fn read(app: &App, ctx: &egui::Context) -> (Self, Layout) {
        let now = chrono::Local::now();
        let clock_text = app.settings.clock_text(&now.format("%H:%M:%S").to_string());
        let day = ResidentDay::new(app.settings.resident_date, now.date_naive());
        let accounts = app.bar_quota_count();
        let wireless = app.wireless_bar_width(ctx);
        let prefs = &app.settings;
        let width = prefs.performance_bar.width(
            prefs.performance_visible_metrics(),
            &prefs.performance_metric_order,
        );
        let performance = width > 0. && app.module_on(crate::app::PERFORMANCE_PAGE);
        let mut layout = Layout::new(true, accounts.max(1), true, true, false, true, true);
        layout.add_performance(if performance { width } else { 20. });
        layout.append_bluetooth(if wireless > 0. { wireless } else { 24. });
        let show = prefs.show_clock;
        layout.set_clock_width(day.as_ref().map_or_else(
            || paint::resident_clock_width(ctx, &clock_text),
            |d| d.group_width(ctx, show.then_some(&clock_text)),
        ));
        if let Some(extra) = app.weather_pill_extra(ctx) {
            layout.widen(WEATHER, extra);
        }
        app.fit_resident_quotas(ctx, &mut layout);
        (
            Self {
                accounts,
                wireless,
                performance,
                clock_text,
                clock_visible: show,
                day,
            },
            layout,
        )
    }
    pub fn active(&self, app: &App, slot: usize) -> bool {
        match slot {
            CLOCK => self.clock_visible || self.day.is_some(),
            MUSIC => app.media.is_music(),
            PET => app.pet_enabled() && !app.side(),
            BATTERY => app.settings.show_battery && app.resident_power.0.is_some(),
            WEATHER => app.weather_pill().is_some(),
            QUOTA => self.accounts > 0,
            FOCUS => app.pomo.running,
            PERFORMANCE => app.performance_on_bar(),
            BLUETOOTH => self.wireless > 0.,
            _ => false,
        }
    }
    pub fn name(&self, slot: usize) -> &'static str {
        match slot {
            CLOCK => match (&self.day, self.clock_visible) {
                (Some(_), true) => crate::tr!("时间和日期", "Time and date"),
                (Some(_), false) => crate::tr!("日期", "Date"),
                _ => crate::tr!("时间", "Time"),
            },
            BATTERY => crate::tr!("电脑电量", "Computer Battery"),
            QUOTA => crate::tr!("AI 额度", "AI usage"),
            MUSIC => crate::tr!("音乐", "Music"),
            PET => crate::tr!("吉祥物", "Mascot"),
            WEATHER => crate::tr!("天气", "Weather"),
            FOCUS => crate::tr!("专注", "Focus"),
            PERFORMANCE => crate::tr!("系统性能", "System performance"),
            BLUETOOTH => crate::tr!("无线设备电量", "Wireless Battery Levels"),
            _ => "",
        }
    }
    pub fn draw(&self, app: &mut App, c: &Card, layout: &Layout, slot: usize, x: f32) {
        let y = paint::RESIDENT_CENTER_Y;
        match slot {
            BATTERY => paint::battery(c, x, y, app.resident_power.0, app.resident_power.1, 1.),
            PET => app.pet.draw(c, x, app.t, app.skin_palette()),
            FOCUS => crate::focus_bar::draw(
                c,
                x,
                y,
                app.t,
                &app.pomo,
                app.phase_secs(app.pomo.phase),
                false,
            ),
            MUSIC => paint::playback_bars(c, x, y, app.t, app.media.playing, theme::WHITE),
            WEATHER => {
                if let Some(w) = app.weather_pill() {
                    app.paint_pill_weather(c, x, layout, w);
                } else {
                    crate::weather_ui::icon(c, x, y, 16., crate::weather::Kind::Partly);
                }
            }
            CLOCK => {
                if let Some(date) = &self.day {
                    date.draw_group(c, x, self.clock_visible.then_some(&self.clock_text));
                } else {
                    let left = x - paint::resident_clock_width(c.ui.ctx(), &self.clock_text) / 2.;
                    paint::resident_clock(c, left, y, &self.clock_text);
                }
            }
            PERFORMANCE => {
                if self.performance {
                    app.paint_performance_bar(c, x);
                } else {
                    c.arc(x, y, 7., 2.25, 7.18, 2., theme::GRAY);
                    c.seg((x, y), (x + 3., y - 3.5), 1.8, theme::WHITE);
                }
            }
            QUOTA if self.accounts > 0 => app.draw_quota_bar(c, layout.width / 2., layout),
            BLUETOOTH if self.wireless > 0. => app.draw_wireless_bar(c, layout.width / 2., layout),
            QUOTA | BLUETOOTH => {
                c.ring_centered(
                    x,
                    y,
                    (paint::RESIDENT_RING_SIZE - paint::RESIDENT_RING_STROKE) / 2.,
                    paint::RESIDENT_RING_STROKE,
                    theme::GRAY,
                );
                if slot == QUOTA {
                    c.text(x, y + 3., "AI", 7., W::Bold, theme::WHITE, H::Center);
                } else {
                    paint::page_shortcut_icon(c, crate::app::BLUETOOTH_PAGE, x, y, theme::WHITE);
                }
            }
            _ => {}
        }
    }
}
