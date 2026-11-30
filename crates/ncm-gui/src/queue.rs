use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

use eframe::egui;
use ncm2mp3::desktop::{self, ExistingFile, FileResult};

pub struct Entry {
    pub input: PathBuf,
    pub status: Status,
}

pub enum Status {
    Queued,
    Converting,
    Complete(FileResult),
    Failed(String),
}

#[derive(Default)]
pub struct Counts {
    pub queued: usize,
    pub written: usize,
    pub skipped: usize,
    pub failed: usize,
}

impl Counts {
    pub fn finished(&self) -> usize {
        self.written + self.skipped + self.failed
    }
}

#[derive(Default)]
pub struct Queue {
    pub entries: Vec<Entry>,
    pub notice: Option<(String, String)>,
    worker: Option<Worker>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Importing,
    Converting,
    Stopping,
}

struct Worker {
    task: Task,
    events: Receiver<Event>,
}

enum Task {
    Import,
    Convert(Arc<AtomicBool>),
}

impl Task {
    fn activity(&self) -> Activity {
        match self {
            Self::Import => Activity::Importing,
            Self::Convert(stop) if stop.load(Ordering::Relaxed) => Activity::Stopping,
            Self::Convert(_) => Activity::Converting,
        }
    }
}

enum Event {
    Imported {
        files: Vec<PathBuf>,
        issues: Vec<String>,
    },
    Converting(usize),
    Converted(usize, Status),
    Finished,
}

impl Queue {
    pub fn activity(&self) -> Option<Activity> {
        self.worker.as_ref().map(|worker| worker.task.activity())
    }

    pub fn common_source_directory(&self) -> Option<&Path> {
        let mut entries = self.entries.iter();
        let directory = entries.next()?.input.parent()?;
        entries
            .all(|entry| entry.input.parent() == Some(directory))
            .then_some(directory)
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for entry in &self.entries {
            match &entry.status {
                Status::Queued => counts.queued += 1,
                Status::Converting => {}
                Status::Complete(FileResult::Written { .. }) => counts.written += 1,
                Status::Complete(FileResult::Skipped(_)) => counts.skipped += 1,
                Status::Failed(_) => counts.failed += 1,
            }
        }
        counts
    }

    pub fn import(&mut self, sources: Vec<PathBuf>, recursive: bool, ctx: &egui::Context) {
        self.start(Task::Import, ctx, move |send| {
            let mut files = Vec::new();
            let mut issues = Vec::new();
            for source in sources {
                match desktop::find_files(&source, recursive) {
                    Ok(found) if found.is_empty() => {
                        issues.push(format!("{} 中没有可添加的 .ncm 文件", source.display()));
                    }
                    Ok(found) => files.extend(found),
                    Err(error) => issues.push(format!("{}\n{error:#}", source.display())),
                }
            }
            send(Event::Imported { files, issues });
        });
    }

    pub fn convert(
        &mut self,
        output_override: Option<PathBuf>,
        existing: ExistingFile,
        ctx: &egui::Context,
    ) {
        let inputs: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry.status, Status::Queued))
            .map(|(index, entry)| (index, entry.input.clone()))
            .collect();
        let stop = Arc::new(AtomicBool::new(false));
        self.start(Task::Convert(Arc::clone(&stop)), ctx, move |send| {
            for (index, input) in inputs {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                send(Event::Converting(index));
                let result =
                    match desktop::convert_file(&input, output_override.as_deref(), existing) {
                        Ok(result) => Status::Complete(result),
                        Err(error) => Status::Failed(format!("{error:#}")),
                    };
                send(Event::Converted(index, result));
            }
        });
    }

    pub fn stop(&mut self) {
        if let Some(Worker {
            task: Task::Convert(stop),
            ..
        }) = &self.worker
        {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn start(
        &mut self,
        task: Task,
        ctx: &egui::Context,
        work: impl FnOnce(&dyn Fn(Event)) + Send + 'static,
    ) {
        if self.worker.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let worker = thread::Builder::new()
            .name("ncm-conversion-worker".into())
            .spawn(move || {
                let send = |event| {
                    if tx.send(event).is_ok() {
                        ctx.request_repaint();
                    }
                };
                work(&send);
                send(Event::Finished);
            });

        match worker {
            Ok(_) => {
                self.notice = None;
                self.worker = Some(Worker { task, events: rx });
            }
            Err(error) => {
                self.notice = Some(("无法启动后台任务".into(), error.to_string()));
            }
        }
    }

    pub fn poll(&mut self) {
        let Some(worker) = self.worker.take() else {
            return;
        };
        loop {
            match worker.events.try_recv() {
                Ok(Event::Imported { files, issues }) => self.finish_import(files, issues),
                Ok(Event::Converting(index)) => self.entries[index].status = Status::Converting,
                Ok(Event::Converted(index, status)) => self.entries[index].status = status,
                Ok(Event::Finished) => {
                    if worker.task.activity() == Activity::Stopping {
                        let remaining = self.counts().queued;
                        if remaining > 0 {
                            self.notice = Some((
                                format!("批次已停止，剩余 {remaining} 个文件"),
                                "点击「开始转换」继续处理队列。".into(),
                            ));
                        }
                    }
                    break;
                }
                Err(TryRecvError::Empty) => {
                    self.worker = Some(worker);
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    let detail = "后台任务提前结束，可重试剩余文件。";
                    for entry in &mut self.entries {
                        if matches!(entry.status, Status::Converting) {
                            entry.status = Status::Failed(detail.into());
                        }
                    }
                    self.notice = Some(("后台任务中断".into(), detail.into()));
                    break;
                }
            }
        }
    }

    fn finish_import(&mut self, files: Vec<PathBuf>, issues: Vec<String>) {
        let original_count = self.entries.len();
        let mut seen: HashSet<_> = self
            .entries
            .iter()
            .map(|entry| entry.input.clone())
            .collect();
        self.entries.extend(files.into_iter().filter_map(|input| {
            seen.insert(input.clone()).then_some(Entry {
                input,
                status: Status::Queued,
            })
        }));

        if !issues.is_empty() {
            self.notice = Some((
                format!("有 {} 个所选项目未能导入", issues.len()),
                issues.join("\n\n"),
            ));
        } else if self.entries.len() == original_count {
            self.notice = Some(("所选文件已在队列中".into(), String::new()));
        }
    }
}
