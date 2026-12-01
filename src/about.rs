//! Project identity, release checks and local support tools.
use crate::{
    app::{App, Cmd},
    extras::{settings_card, settings_hint, switch},
    updates,
};
use eframe::egui::{self, RichText};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct About {
    request: Option<mpsc::Receiver<Result<Option<String>, String>>>,
    last: Option<Instant>,
    result: Option<Result<Option<String>, String>>,
    diagnostic: String,
}
impl About {
    fn check(&mut self, ctx: &egui::Context) {
        if self.request.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.last = Some(Instant::now());
        self.request = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(updates::stable_version());
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            ctx.request_repaint();
        });
    }
    pub(crate) fn tick(&mut self, ctx: &egui::Context, automatic: bool) {
        if let Some(rx) = &self.request {
            match rx.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.request = None;
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err(crate::tr!(
                        "检查已中断，可再次检查。",
                        "The check stopped. Try again."
                    )
                    .into()));
                    self.request = None;
                }
                _ => {}
            }
        }
        if automatic && self.request.is_none() {
            let interval = Duration::from_secs(3 * 3600);
            let remaining = self.last.map_or(Duration::ZERO, |last| {
                interval.saturating_sub(last.elapsed())
            });
            if remaining.is_zero() {
                self.check(ctx);
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }
}

fn log_entries(ui: &mut egui::Ui, block: &str) {
    let mut lines = block.lines();
    if let Some(version) = lines.next() {
        ui.strong(version);
    }
    for item in lines.filter_map(|line| line.strip_prefix("- ")) {
        ui.horizontal_top(|ui| {
            ui.weak("•");
            ui.add(egui::Label::new(item).wrap());
        });
    }
}

impl App {
    pub(crate) fn about_settings(&mut self, ui: &mut egui::Ui) {
        let repo = updates::REPOSITORY;
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Image::from_bytes(
                        "bytes://dabai/about-mark.png",
                        include_bytes!("../assets/dabai-mark.png").as_slice(),
                    )
                    .fit_to_exact_size(egui::vec2(44., 44.)),
                );
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("大白的岛-灵动胶囊").size(19.).strong());
                        ui.label(crate::DISPLAY_VERSION);
                    });
                    ui.label(crate::tr!(
                        "作者与维护者  XUAN-JI",
                        "Author and maintainer  XUAN-JI"
                    ));
                });
            });
            settings_hint(ui,crate::tr!("在 Windows 桌面边缘查看 AI 会话、消息和额度，控制音乐，记录待办。","AI sessions, notifications, balances, music and tasks at the edge of your Windows desktop."));
        });
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(crate::tr!("自动检查更新", "Automatic update checks"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    switch(ui, &mut self.settings.dabai.check_releases);
                });
            });
            settings_hint(
                ui,
                crate::tr!(
                    "开启后每 3 小时检查 GitHub 正式版，可在发布页下载安装包。",
                    "Check GitHub every three hours. Installers are available from Releases."
                ),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.about.request.is_none(),
                        egui::Button::new(crate::tr!("检查更新", "Check for Updates")),
                    )
                    .clicked()
                {
                    self.about.check(ui.ctx());
                }
                if ui
                    .link(crate::tr!("GitHub 发布页", "GitHub Releases"))
                    .clicked()
                {
                    self.pending.push(Cmd::OpenUrl(format!("{repo}/releases")));
                }
                if self.about.request.is_some() {
                    ui.weak(crate::tr!("正在检查…", "Checking…"));
                } else if let Some(result) = &self.about.result {
                    match result {
                        Ok(Some(version)) => {
                            ui.strong(crate::tr!("发现新版本 {version}","New version {version}";));
                        }
                        Ok(None) => {
                            ui.weak(crate::tr!("已是最新正式版本", "Up to date"));
                        }
                        Err(err) => {
                            ui.weak(err);
                        }
                    }
                }
            });
        });
        settings_card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .link(crate::tr!("GitHub 项目主页", "GitHub project"))
                    .clicked()
                {
                    self.pending.push(Cmd::OpenUrl(repo.into()));
                }
                if ui.link(crate::tr!("反馈问题", "Report an issue")).clicked() {
                    self.pending.push(Cmd::OpenUrl(format!("{repo}/issues")));
                }
            });
            ui.separator();
            ui.strong(crate::tr!("问题排查", "Troubleshooting"));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(crate::tr!("打开本地数据目录", "Open Data Folder"))
                    .clicked()
                {
                    self.pending.push(Cmd::Open(crate::model::config_dir()));
                }
                if ui
                    .button(crate::tr!("导出诊断包…", "Export diagnostics…"))
                    .clicked()
                {
                    self.about.diagnostic = match crate::diagnostics_tool::launch() {
                        Ok(()) => crate::tr!(
                            "诊断包将保存到本机。",
                            "The diagnostics archive will be saved locally."
                        )
                        .into(),
                        Err(_) => crate::tr!(
                            "无法启动诊断程序，请查看本地数据目录。",
                            "Could not start diagnostics. Open the local data folder."
                        )
                        .into(),
                    };
                }
            });
            if !self.about.diagnostic.is_empty() {
                settings_hint(ui, &self.about.diagnostic);
            }
        });
        settings_card(ui, |ui| {
            ui.strong(crate::tr!("更新日志", "Changelog (Chinese)"));
            let mut versions = include_str!("../CHANGELOG.md").split("\n## ").skip(1);
            if let Some(current) = versions.next() {
                log_entries(ui, current);
            }
            egui::CollapsingHeader::new(crate::tr!("历史版本", "Earlier versions")).show(
                ui,
                |ui| {
                    for block in versions {
                        log_entries(ui, block);
                        ui.add_space(6.);
                    }
                },
            );
        });
        settings_card(ui, |ui| {
            ui.strong(crate::tr!("许可与致谢", "License and credits"));
            ui.label("© 2026 XUAN-JI");
            settings_hint(
                ui,
                crate::tr!(
                    "本项目的原创内容与修改采用 MIT 许可。",
                    "Original contributions and modifications are licensed under MIT."
                ),
            );
            egui::CollapsingHeader::new(crate::tr!(
                "开源许可与第三方声明",
                "Open-source licenses and third-party notices"
            ))
            .show(ui, |ui| {
                ui.label(crate::tr!(
                    "液态玻璃 · 轻九九九（@cayww）",
                    "Liquid Glass · @cayww"
                ));
                egui::CollapsingHeader::new(crate::tr!("项目许可证", "Project license")).show(
                    ui,
                    |ui| {
                        ui.add(
                            egui::Label::new(include_str!("../LICENSE"))
                                .wrap()
                                .selectable(true),
                        );
                    },
                );
                if ui
                    .link(crate::tr!(
                        "查看完整第三方声明",
                        "View all third-party notices"
                    ))
                    .clicked()
                {
                    if let Some(path) = std::env::current_exe()
                        .ok()
                        .and_then(|exe| exe.parent().map(|dir| dir.join("THIRD_PARTY_NOTICES.txt")))
                        .filter(|p| p.is_file())
                    {
                        self.pending.push(Cmd::Open(path));
                    } else {
                        self.pending.push(Cmd::OpenUrl(format!(
                            "{repo}/blob/main/THIRD_PARTY_NOTICES.txt"
                        )));
                    }
                }
            });
        });
    }
}
