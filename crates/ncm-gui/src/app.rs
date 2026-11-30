use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Button, Color32, Context, Frame, Label, Margin, ProgressBar, RichText, ScrollArea, Sides,
    Stroke, TextureHandle, Ui, Vec2,
};
use ncm2mp3::desktop::{ExistingFile, FileResult};
use rfd::FileDialog;

use crate::queue::{Activity, Counts, Queue, Status};
use crate::settings::{self, Preferences};
use crate::shell;
use crate::theme::{
    self, Icon, BACKGROUND, BORDER, CAUTION, CAUTION_SOFT, ERROR, ERROR_SOFT, MUTED, NEUTRAL_SOFT,
    PRIMARY, PRIMARY_SOFT, SUCCESS, SUCCESS_SOFT,
};

pub fn run() -> eframe::Result {
    let icon = image::load_from_memory_with_format(
        include_bytes!("../assets/ncm2mp3.ico"),
        image::ImageFormat::Ico,
    )
    .expect("the embedded app icon must be a valid ICO")
    .into_rgba8();
    let icon = Arc::new(egui::IconData {
        width: icon.width(),
        height: icon.height(),
        rgba: icon.into_raw(),
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([840.0, 620.0])
            .with_min_inner_size([660.0, 500.0])
            .with_drag_and_drop(true)
            .with_icon(Arc::clone(&icon)),
        ..Default::default()
    };

    eframe::run_native(
        "NCM 转换器",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Light);
            cc.egui_ctx
                .style_mut_of(egui::Theme::Light, theme::configure);
            let logo = cc.egui_ctx.load_texture(
                "ncm2mp3-icon",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions::LINEAR,
            );
            let preferences_path = settings::path();
            let preferences = preferences_path
                .as_deref()
                .map(Preferences::load)
                .unwrap_or_default();
            Ok(Box::new(App {
                logo,
                queue: Queue::default(),
                output_override: None,
                preferences,
                preferences_path,
                rename_on_conflict: false,
            }))
        }),
    )
}

struct App {
    logo: TextureHandle,
    queue: Queue,
    output_override: Option<PathBuf>,
    preferences: Preferences,
    preferences_path: Option<PathBuf>,
    rename_on_conflict: bool,
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.queue.poll();
        let sources: Vec<_> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if !sources.is_empty() {
            if self.queue.activity().is_none() {
                self.queue.import(sources, self.preferences.recursive, ctx);
            } else {
                self.queue.notice = Some(("任务进行中，请完成后再拖入文件".into(), String::new()));
            }
        }
    }

    fn ui(&mut self, root: &mut Ui, frame: &mut eframe::Frame) {
        let counts = self.queue.counts();
        egui::Panel::bottom("conversion-controls")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::symmetric(24, 12)),
            )
            .show(root, |ui| self.controls(ui, &counts));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BACKGROUND)
                    .inner_margin(Margin::symmetric(24, 20)),
            )
            .show(root, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 48.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Image::from_texture(&self.logo)
                                .fit_to_exact_size(Vec2::splat(46.0)),
                        );
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new("NCM 转换器").size(25.0).strong());
                            ui.label(
                                RichText::new("批量还原 MP3、FLAC、M4A 等原始音频")
                                    .size(13.0)
                                    .color(MUTED),
                            );
                        });
                    },
                );
                ui.add_space(10.0);
                self.import_area(ui, frame);
                ui.add_space(4.0);
                self.output_area(ui, frame);
                if let Some((message, detail)) = &self.queue.notice {
                    Frame::new()
                        .fill(CAUTION_SOFT)
                        .corner_radius(8)
                        .inner_margin(Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let label = ui.add(
                                Label::new(RichText::new(message).size(13.0).color(CAUTION))
                                    .truncate(),
                            );
                            if !detail.is_empty() {
                                label.on_hover_ui(|ui| {
                                    ui.set_max_width(480.0);
                                    ui.label(detail);
                                });
                            }
                        });
                }
                ui.add_space(6.0);
                self.entries(ui);
            });
    }
}

impl App {
    fn save_preferences(&mut self) {
        if let Some(path) = &self.preferences_path {
            if let Err(error) = self.preferences.save(path) {
                self.queue.notice = Some(("无法保存设置".into(), error.to_string()));
            }
        }
    }

    fn import_area(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let idle = self.queue.activity().is_none();
        let hovering = idle && ui.input(|input| !input.raw.hovered_files.is_empty());
        let (fill, edge) = if hovering {
            (Color32::from_rgb(224, 231, 255), PRIMARY)
        } else {
            (PRIMARY_SOFT, Color32::from_rgb(204, 214, 249))
        };

        let (_, (files, folder)) = theme::card()
            .fill(fill)
            .stroke(Stroke::new(1.0, edge))
            .inner_margin(Margin::symmetric(16, 13))
            .show(ui, |ui| {
                Sides::new().shrink_left().height(49.0).show(
                    ui,
                    |ui| {
                        theme::icon_tile(ui, Icon::Import, 44.0, Color32::WHITE, PRIMARY);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let title = if hovering {
                                "松开鼠标以添加文件"
                            } else {
                                "拖入 NCM 文件或文件夹"
                            };
                            ui.label(RichText::new(title).size(17.0).strong());
                            ui.add_enabled_ui(idle, |ui| {
                                if ui
                                    .checkbox(
                                        &mut self.preferences.recursive,
                                        RichText::new("扫描子文件夹").size(12.0).color(MUTED),
                                    )
                                    .changed()
                                {
                                    self.save_preferences();
                                }
                            });
                        });
                    },
                    |ui| {
                        let folder = ui
                            .add_enabled(
                                idle,
                                Button::new("添加文件夹").min_size(Vec2::new(0.0, 34.0)),
                            )
                            .clicked();
                        let files =
                            theme::primary_button(ui, "添加文件", idle, Vec2::new(0.0, 34.0))
                                .clicked();
                        (files, folder)
                    },
                )
            })
            .inner;

        if files {
            if let Some(paths) = FileDialog::new()
                .set_parent(frame)
                .set_title("添加 NCM 文件")
                .add_filter("NCM 音频文件", &["ncm"])
                .pick_files()
            {
                self.queue
                    .import(paths, self.preferences.recursive, ui.ctx());
            }
        } else if folder {
            if let Some(path) = FileDialog::new()
                .set_parent(frame)
                .set_title("添加包含 NCM 文件的文件夹")
                .pick_folder()
            {
                self.queue
                    .import(vec![path], self.preferences.recursive, ui.ctx());
            }
        }
    }

    fn output_area(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let idle = self.queue.activity().is_none();
        let manual = self.output_override.is_some();
        let directory = self
            .output_override
            .as_deref()
            .or_else(|| self.queue.common_source_directory());
        let path_text = directory
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "各源文件所在目录".to_owned());

        let (pick, reset, open) = theme::card()
            .inner_margin(Margin::symmetric(16, 9))
            .show(ui, |ui| {
                Sides::new()
                    .shrink_left()
                    .height(62.0)
                    .spacing(12.0)
                    .show(
                        ui,
                        |ui| {
                            theme::icon_tile(ui, Icon::Folder, 34.0, NEUTRAL_SOFT, MUTED);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let label = if manual {
                                    "输出目录"
                                } else {
                                    "默认输出目录"
                                };
                                ui.label(RichText::new(label).strong());
                                ui.add(
                                    Label::new(RichText::new(&path_text).size(12.0).color(MUTED))
                                        .truncate(),
                                )
                                .on_hover_text(&path_text);
                                ui.add_enabled_ui(idle, |ui| {
                                    ui.spacing_mut().interact_size.y = 23.0;
                                    ui.checkbox(
                                        &mut self.rename_on_conflict,
                                        RichText::new("同名时保留两份").size(12.0).color(MUTED),
                                    )
                                    .on_hover_text("给新文件追加编号，例如歌名-1.mp3。");
                                });
                            });
                        },
                        |ui| {
                            let open = ui
                                .add_enabled(directory.is_some(), Button::new("打开目录"))
                                .on_disabled_hover_text(if self.queue.entries.is_empty() {
                                    "添加文件后可打开对应目录"
                                } else {
                                    "当前队列的音频分布在各自的源文件夹"
                                })
                                .clicked();
                            let reset = manual
                                && ui
                                    .add_enabled(idle, theme::quiet_button("恢复默认"))
                                    .clicked();
                            let pick = ui.add_enabled(idle, Button::new("选择目录")).clicked();
                            (pick, reset, open)
                        },
                    )
                    .1
            })
            .inner;
        if pick {
            let mut dialog = FileDialog::new()
                .set_parent(frame)
                .set_title("选择输出目录");
            let recent = self
                .preferences
                .last_output
                .as_deref()
                .filter(|path| path.is_dir());
            if let Some(path) = recent.or(directory) {
                dialog = dialog.set_directory(path);
            }
            if let Some(path) = dialog.pick_folder() {
                self.preferences.last_output = Some(path.clone());
                self.output_override = Some(path);
                self.queue.notice = None;
                self.save_preferences();
                ui.request_repaint();
            }
        } else if reset {
            self.output_override = None;
            self.queue.notice = None;
            ui.request_repaint();
        } else if let (true, Some(path)) = (open, directory) {
            if let Err(error) = shell::open(path) {
                self.queue.notice = Some(("无法打开输出目录".into(), error));
            }
        }
    }

    fn entries(&mut self, ui: &mut Ui) {
        let idle = self.queue.activity().is_none();
        let (_, clear) = Sides::new().show(
            ui,
            |ui| {
                ui.label(RichText::new("转换队列").size(16.0).strong());
                ui.label(
                    RichText::new(format!("{} 个文件", self.queue.entries.len()))
                        .size(12.0)
                        .color(MUTED),
                );
            },
            |ui| {
                ui.add_enabled(
                    idle && !self.queue.entries.is_empty(),
                    theme::quiet_button("清空"),
                )
                .clicked()
            },
        );
        if clear {
            self.queue.entries.clear();
            self.queue.notice = None;
            ui.request_repaint();
        }

        let mut remove = None;
        let mut action_error = None;
        theme::card()
            .inner_margin(Margin::symmetric(13, 4))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                if self.queue.entries.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(((ui.available_height() - 62.0) / 2.0).max(0.0));
                        let text = if self.queue.activity() == Some(Activity::Importing) {
                            "正在扫描文件…"
                        } else {
                            "还没有添加文件"
                        };
                        theme::icon_tile(ui, Icon::Audio, 38.0, NEUTRAL_SOFT, MUTED);
                        ui.label(RichText::new(text).size(13.0).color(MUTED));
                    });
                    return;
                }

                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, 49.0, self.queue.entries.len(), |ui, rows| {
                        for index in rows {
                            let entry = &mut self.queue.entries[index];
                            ui.push_id(index, |ui| {
                                if index > 0 {
                                    let rect = ui.available_rect_before_wrap();
                                    let y = rect.top() - ui.spacing().item_spacing.y / 2.0;
                                    ui.painter()
                                        .hline(rect.x_range(), y, Stroke::new(1.0, BORDER));
                                }
                                let (status, color, fill, detail, retryable) = match &entry.status {
                                    Status::Queued => {
                                        ("等待转换", MUTED, NEUTRAL_SOFT, None, false)
                                    }
                                    Status::Converting => {
                                        ("转换中", PRIMARY, PRIMARY_SOFT, None, false)
                                    }
                                    Status::Complete(FileResult::Written {
                                        path,
                                        tag_warning: None,
                                    }) => (
                                        "成功",
                                        SUCCESS,
                                        SUCCESS_SOFT,
                                        Some(path.display().to_string()),
                                        false,
                                    ),
                                    Status::Complete(FileResult::Written {
                                        path,
                                        tag_warning: Some(warning),
                                    }) => (
                                        "标签警告",
                                        CAUTION,
                                        CAUTION_SOFT,
                                        Some(format!("音频已保存至 {}\n{warning}", path.display())),
                                        false,
                                    ),
                                    Status::Complete(FileResult::Skipped(path)) => (
                                        "同名跳过",
                                        CAUTION,
                                        CAUTION_SOFT,
                                        Some(format!("已存在 {}", path.display())),
                                        true,
                                    ),
                                    Status::Failed(error) => {
                                        ("失败", ERROR, ERROR_SOFT, Some(error.clone()), true)
                                    }
                                };
                                let input = entry.input.display().to_string();
                                let name = entry
                                    .input
                                    .file_name()
                                    .unwrap_or(entry.input.as_os_str())
                                    .to_string_lossy();
                                let (_, (retry, remove_entry)) =
                                    Sides::new().shrink_left().height(49.0).spacing(14.0).show(
                                        ui,
                                        |ui| {
                                            theme::icon_tile(
                                                ui,
                                                Icon::Audio,
                                                32.0,
                                                NEUTRAL_SOFT,
                                                MUTED,
                                            );
                                            entry_description(
                                                ui,
                                                &name,
                                                &input,
                                                detail.as_deref().unwrap_or(&input),
                                            );
                                        },
                                        |ui| {
                                            theme::status_badge(ui, status, color, fill);
                                            let remove = ui
                                                .add_enabled(idle, theme::quiet_button("移除"))
                                                .clicked();
                                            let retry = retryable
                                                && ui
                                                    .add_enabled(idle, theme::quiet_button("重试"))
                                                    .clicked();
                                            if let Status::Complete(result) = &entry.status {
                                                let (path, written) = match result {
                                                    FileResult::Written { path, .. } => {
                                                        (path, true)
                                                    }
                                                    FileResult::Skipped(path) => (path, false),
                                                };
                                                if ui
                                                    .add(theme::quiet_button("定位"))
                                                    .on_hover_text("在资源管理器中选中文件")
                                                    .clicked()
                                                {
                                                    if let Err(error) = shell::reveal(path) {
                                                        action_error = Some((
                                                            "无法定位输出文件".into(),
                                                            error,
                                                        ));
                                                    }
                                                }
                                                if written
                                                    && ui
                                                        .add(theme::quiet_button("打开音频"))
                                                        .clicked()
                                                {
                                                    if let Err(error) = shell::open(path) {
                                                        action_error =
                                                            Some(("无法打开音频".into(), error));
                                                    }
                                                }
                                            }
                                            (retry, remove)
                                        },
                                    );
                                if retry {
                                    entry.status = Status::Queued;
                                    ui.request_repaint();
                                }
                                if remove_entry {
                                    remove = Some(index);
                                }
                            });
                        }
                    });
            });
        if let Some(index) = remove {
            self.queue.entries.remove(index);
            ui.request_repaint();
        }
        if let Some(error) = action_error {
            self.queue.notice = Some(error);
            ui.request_repaint();
        }
    }

    fn controls(&mut self, ui: &mut Ui, counts: &Counts) {
        let total = self.queue.entries.len();
        let finished = counts.finished();
        let busy = self.queue.activity();
        let enabled = busy.is_none() && counts.queued > 0;
        let label = match busy {
            Some(Activity::Importing) => "扫描中…",
            Some(Activity::Converting) => "转换中…",
            Some(Activity::Stopping) => "正在停止…",
            None => "开始转换",
        };
        let (_, (start, stop)) = Sides::new().shrink_left().height(43.0).spacing(24.0).show(
            ui,
            |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("已处理 {finished} / {total}"))
                                .size(14.0)
                                .strong(),
                        );
                        if finished > 0 {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "成功 {}   跳过 {}   失败 {}",
                                    counts.written, counts.skipped, counts.failed
                                ))
                                .size(12.0)
                                .color(MUTED),
                            );
                        }
                    });
                    let progress = if total == 0 {
                        0.0
                    } else {
                        finished as f32 / total as f32
                    };
                    ui.scope(|ui| {
                        ui.visuals_mut().extreme_bg_color = NEUTRAL_SOFT;
                        ui.add(
                            ProgressBar::new(progress)
                                .fill(if finished == 0 { NEUTRAL_SOFT } else { PRIMARY })
                                .desired_width(ui.available_width())
                                .desired_height(6.0)
                                .corner_radius(3),
                        );
                    });
                });
            },
            |ui| {
                let start =
                    theme::primary_button(ui, label, enabled, Vec2::new(134.0, 40.0)).clicked();
                let stop = matches!(busy, Some(Activity::Converting | Activity::Stopping))
                    && ui
                        .add_enabled(
                            busy == Some(Activity::Converting),
                            Button::new("停止").min_size(Vec2::new(66.0, 40.0)),
                        )
                        .on_hover_text("当前文件完成后停止，未处理的文件保留在队列中。")
                        .clicked();
                (start, stop)
            },
        );
        if stop {
            self.queue.stop();
            ui.request_repaint();
        } else if start {
            let existing = if self.rename_on_conflict {
                ExistingFile::Rename
            } else {
                ExistingFile::Skip
            };
            self.queue
                .convert(self.output_override.clone(), existing, ui.ctx());
        }
    }
}

fn entry_description(ui: &mut Ui, name: &str, input: &str, detail: &str) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 34.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(Label::new(RichText::new(name).strong()).truncate())
                .on_hover_text(input);
            ui.add(
                Label::new(
                    RichText::new(detail.lines().next().unwrap_or_default())
                        .size(12.0)
                        .color(MUTED),
                )
                .truncate(),
            )
            .on_hover_ui(|ui| {
                ui.set_max_width(480.0);
                ui.label(detail);
            });
        },
    );
}
