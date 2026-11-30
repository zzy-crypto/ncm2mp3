use std::path::PathBuf;

use eframe::egui::{
    self, Button, Color32, Context, Frame, Label, Margin, ProgressBar, RichText, ScrollArea, Sides,
    Stroke, Ui, Vec2,
};
use ncm2mp3::desktop::{ExistingFile, FileResult};
use rfd::FileDialog;

use crate::queue::{Activity, Counts, Queue, Status};
use crate::settings::{self, Preferences};
use crate::shell;

const BACKGROUND: Color32 = Color32::from_rgb(245, 247, 251);
const INK: Color32 = Color32::from_rgb(22, 33, 56);
const MUTED: Color32 = Color32::from_rgb(82, 95, 119);
const BORDER: Color32 = Color32::from_rgb(221, 228, 239);
const PRIMARY: Color32 = Color32::from_rgb(42, 80, 193);
const SUCCESS: Color32 = Color32::from_rgb(18, 113, 80);
const CAUTION: Color32 = Color32::from_rgb(139, 84, 13);
const ERROR: Color32 = Color32::from_rgb(164, 46, 49);

pub fn run() -> eframe::Result {
    let icon = image::load_from_memory_with_format(
        include_bytes!("../assets/ncm2mp3.ico"),
        image::ImageFormat::Ico,
    )
    .expect("the embedded app icon must be a valid ICO")
    .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 640.0])
            .with_min_inner_size([660.0, 500.0])
            .with_drag_and_drop(true)
            .with_icon(egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            }),
        ..Default::default()
    };

    eframe::run_native(
        "NCM 转换器",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Light);
            cc.egui_ctx.style_mut_of(egui::Theme::Light, |style| {
                style.spacing.item_spacing = Vec2::new(8.0, 7.0);
                style.spacing.interact_size.y = 30.0;
                style.spacing.button_padding = Vec2::new(11.0, 6.0);
                style.visuals.override_text_color = Some(INK);
            });
            let preferences_path = settings::path();
            let preferences = preferences_path
                .as_deref()
                .map(Preferences::load)
                .unwrap_or_default();
            Ok(Box::new(App {
                preferences,
                preferences_path,
                ..App::default()
            }))
        }),
    )
}

#[derive(Default)]
struct App {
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
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::symmetric(24, 14)),
            )
            .show(root, |ui| self.controls(ui, &counts));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND).inner_margin(24))
            .show(root, |ui| {
                ui.label(RichText::new("NCM 转换器").size(29.0).strong());
                ui.label(RichText::new("批量还原为 MP3、FLAC、M4A 等原始音频格式").color(MUTED));
                ui.add_space(12.0);
                self.import_area(ui, frame);
                ui.add_space(6.0);
                self.output_area(ui, frame);
                if let Some((message, detail)) = &self.queue.notice {
                    ui.label(RichText::new(message).color(CAUTION))
                        .on_hover_text(detail);
                }
                ui.add_space(8.0);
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
            (Color32::from_rgb(222, 234, 255), PRIMARY)
        } else {
            (
                Color32::from_rgb(235, 242, 255),
                Color32::from_rgb(186, 205, 245),
            )
        };

        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, edge))
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::hover());
                    let center = rect.center();
                    let painter = ui.painter();
                    painter.circle_filled(center, 21.0, Color32::WHITE);
                    let stroke = Stroke::new(2.0, PRIMARY);
                    painter.line_segment(
                        [center - egui::vec2(0.0, 8.0), center + egui::vec2(0.0, 3.0)],
                        stroke,
                    );
                    painter.line_segment(
                        [center - egui::vec2(5.0, 2.0), center + egui::vec2(0.0, 3.0)],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            center + egui::vec2(5.0, -2.0),
                            center + egui::vec2(0.0, 3.0),
                        ],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            center + egui::vec2(-7.0, 8.0),
                            center + egui::vec2(7.0, 8.0),
                        ],
                        stroke,
                    );

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let title = if hovering {
                            "松开鼠标以添加文件"
                        } else {
                            "拖入 .ncm 文件或文件夹"
                        };
                        ui.label(RichText::new(title).size(18.0).strong().color(PRIMARY));
                        ui.add_enabled_ui(idle, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button("添加文件").clicked() {
                                    if let Some(paths) = FileDialog::new()
                                        .set_parent(frame)
                                        .set_title("添加 NCM 文件")
                                        .add_filter("NCM 音频文件", &["ncm"])
                                        .pick_files()
                                    {
                                        self.queue.import(
                                            paths,
                                            self.preferences.recursive,
                                            ui.ctx(),
                                        );
                                    }
                                }
                                if ui.button("添加文件夹").clicked() {
                                    if let Some(path) = FileDialog::new()
                                        .set_parent(frame)
                                        .set_title("添加包含 NCM 文件的文件夹")
                                        .pick_folder()
                                    {
                                        self.queue.import(
                                            vec![path],
                                            self.preferences.recursive,
                                            ui.ctx(),
                                        );
                                    }
                                }
                                ui.add_space(5.0);
                                if ui
                                    .checkbox(&mut self.preferences.recursive, "扫描子文件夹")
                                    .changed()
                                {
                                    self.save_preferences();
                                }
                            });
                        });
                    });
                });
            });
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

        let (_, (pick, reset, open)) = Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                let actions = Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        let label = if manual {
                            "输出目录"
                        } else {
                            "默认输出目录"
                        };
                        ui.label(RichText::new(label).strong());
                        ui.add(Label::new(RichText::new(&path_text).color(MUTED)).truncate())
                            .on_hover_text(&path_text);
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
                        let reset =
                            manual && ui.add_enabled(idle, Button::new("恢复默认")).clicked();
                        let pick = ui.add_enabled(idle, Button::new("选择目录")).clicked();
                        (pick, reset, open)
                    },
                );
                ui.add_enabled_ui(idle, |ui| {
                    ui.checkbox(&mut self.rename_on_conflict, "同名时保留两份")
                        .on_hover_text("给新文件追加编号，例如歌名-1.mp3。");
                });
                actions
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
                ui.label(RichText::new("转换队列").size(17.0).strong());
                ui.label(
                    RichText::new(format!("{} 个文件", self.queue.entries.len())).color(MUTED),
                );
            },
            |ui| {
                ui.add_enabled(idle && !self.queue.entries.is_empty(), Button::new("清空"))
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
        Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                if self.queue.entries.is_empty() {
                    ui.centered_and_justified(|ui| {
                        let text = if self.queue.activity() == Some(Activity::Importing) {
                            "正在扫描文件…"
                        } else {
                            "队列为空"
                        };
                        ui.label(RichText::new(text).color(MUTED));
                    });
                    return;
                }

                ScrollArea::vertical().show_rows(ui, 50.0, self.queue.entries.len(), |ui, rows| {
                    for index in rows {
                        let entry = &mut self.queue.entries[index];
                        ui.push_id(index, |ui| {
                            let (status, color, detail, retryable) = match &entry.status {
                                Status::Queued => ("等待转换", MUTED, None, false),
                                Status::Converting => ("转换中", PRIMARY, None, false),
                                Status::Complete(FileResult::Written {
                                    path,
                                    tag_warning: None,
                                }) => ("成功", SUCCESS, Some(path.display().to_string()), false),
                                Status::Complete(FileResult::Written {
                                    path,
                                    tag_warning: Some(warning),
                                }) => (
                                    "标签警告",
                                    CAUTION,
                                    Some(format!("音频已保存至 {}\n{warning}", path.display())),
                                    false,
                                ),
                                Status::Complete(FileResult::Skipped(path)) => (
                                    "同名跳过",
                                    CAUTION,
                                    Some(format!("已存在 {}", path.display())),
                                    true,
                                ),
                                Status::Failed(error) => ("失败", ERROR, Some(error.clone()), true),
                            };
                            let input = entry.input.display().to_string();
                            let name = entry
                                .input
                                .file_name()
                                .unwrap_or(entry.input.as_os_str())
                                .to_string_lossy();
                            let (_, (retry, remove_entry)) =
                                Sides::new().shrink_left().height(50.0).show(
                                    ui,
                                    |ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.add(
                                                Label::new(RichText::new(name.as_ref()).strong())
                                                    .truncate(),
                                            )
                                            .on_hover_text(&input);
                                            let detail = detail.as_deref().unwrap_or(&input);
                                            ui.add(
                                                Label::new(
                                                    RichText::new(
                                                        detail.lines().next().unwrap_or_default(),
                                                    )
                                                    .size(12.0)
                                                    .color(MUTED),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_ui(|ui| {
                                                ui.set_max_width(480.0);
                                                ui.label(detail);
                                            });
                                        });
                                    },
                                    |ui| {
                                        let remove =
                                            ui.add_enabled(idle, Button::new("移除")).clicked();
                                        let retry = retryable
                                            && ui.add_enabled(idle, Button::new("重试")).clicked();
                                        if let Status::Complete(result) = &entry.status {
                                            let (path, written) = match result {
                                                FileResult::Written { path, .. } => (path, true),
                                                FileResult::Skipped(path) => (path, false),
                                            };
                                            if ui
                                                .button("定位")
                                                .on_hover_text("在资源管理器中选中文件")
                                                .clicked()
                                            {
                                                if let Err(error) = shell::reveal(path) {
                                                    action_error =
                                                        Some(("无法定位输出文件".into(), error));
                                                }
                                            }
                                            if written && ui.button("打开音频").clicked() {
                                                if let Err(error) = shell::open(path) {
                                                    action_error =
                                                        Some(("无法打开音频".into(), error));
                                                }
                                            }
                                        }
                                        ui.label(RichText::new(status).strong().color(color));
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
        let (_, (start, stop)) = Sides::new().shrink_left().height(45.0).spacing(22.0).show(
            ui,
            |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("已处理 {finished} / {total}")).strong());
                        if finished > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "成功 {}   跳过 {}   失败 {}",
                                    counts.written, counts.skipped, counts.failed
                                ))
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
                        ui.visuals_mut().extreme_bg_color = BORDER;
                        ui.add(
                            ProgressBar::new(progress)
                                .fill(if finished == 0 { BORDER } else { PRIMARY })
                                .desired_height(6.0)
                                .corner_radius(3),
                        );
                    });
                });
            },
            |ui| {
                let button = Button::new(RichText::new(label).strong().color(Color32::WHITE))
                    .fill(PRIMARY)
                    .corner_radius(8)
                    .min_size(Vec2::new(124.0, 39.0));
                let start = ui.add_enabled(enabled, button).clicked();
                let stop = matches!(busy, Some(Activity::Converting | Activity::Stopping))
                    && ui
                        .add_enabled(busy == Some(Activity::Converting), Button::new("停止"))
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
