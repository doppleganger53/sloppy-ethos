use eframe::egui::{self, Ui};
use ethos_model::timeline::{
    is_runtime_difference, BackupHistory, BackupModel, MatchStatus, Timeline, TimelineChange,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub struct HistoryPair {
    pub earlier: BackupModel,
    pub later: BackupModel,
    pub earlier_date: String,
    pub later_date: String,
    pub show_runtime: bool,
}

#[derive(Default)]
pub struct BackupBrowser {
    pub open: bool,
    pub show_runtime: bool,
    folder: Option<PathBuf>,
    pending: Option<Receiver<ethos_model::Result<BackupHistory>>>,
    history: Option<BackupHistory>,
    seed_snapshot: usize,
    seed_model: Option<usize>,
    selections: BTreeMap<usize, usize>,
    timeline: Option<Timeline>,
    error: Option<String>,
}

impl BackupBrowser {
    pub fn report(&mut self, error: String) {
        self.error = Some(error);
    }

    fn scan(&mut self, path: PathBuf, ctx: egui::Context) {
        let (sender, receiver) = mpsc::channel();
        *self = Self {
            open: true,
            folder: Some(path.clone()),
            pending: Some(receiver),
            ..Self::default()
        };
        std::thread::spawn(move || {
            let _ = sender.send(BackupHistory::scan(&path));
            ctx.request_repaint();
        });
    }

    fn poll_scan(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(history)) => {
                self.seed_snapshot = history
                    .snapshots
                    .iter()
                    .rposition(|snapshot| !snapshot.models.is_empty())
                    .unwrap_or_default();
                self.seed_model = only_model(&history, self.seed_snapshot);
                self.history = Some(history);
                self.trace();
            }
            Ok(Err(error)) => self.error = Some(error.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.error = Some("The backup folder scan stopped.".into());
            }
        }
        self.pending = None;
    }

    fn trace(&mut self) {
        self.error = None;
        self.timeline = None;
        let (Some(history), Some(seed_model)) = (&self.history, self.seed_model) else {
            return;
        };
        // Keep runtime differences in memory so the checkbox does not re-read backup files.
        match history.trace_from(self.seed_snapshot, seed_model, &self.selections, true) {
            Ok(timeline) => self.timeline = Some(timeline),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Option<HistoryPair> {
        self.poll_scan();
        if !self.open {
            return None;
        }
        let mut choose_folder = false;
        let modal = egui::Modal::new(egui::Id::unique("backup_history")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).clamp(100.0, 650.0));
            ui.heading("Backup history");
            choose_folder = ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Button::new("Choose backups folder…"),
                )
                .clicked();
            if let Some(folder) = &self.folder {
                ui.label(folder.display().to_string());
            }
            if self.pending.is_some() {
                ui.label("Scanning backup folders…");
            }
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            let pair = egui::ScrollArea::vertical()
                .id_salt("backup_history_contents")
                .max_height((ctx.content_rect().height() - 170.0).max(80.0))
                .show(ui, |ui| self.contents(ui))
                .inner;
            (ui.button("Close").clicked(), pair)
        });

        if choose_folder {
            let mut dialog = rfd::FileDialog::new()
                .set_parent(frame)
                .set_title("Choose the root folder of your ETHOS backups");
            if let Some(folder) = &self.folder {
                dialog = dialog.set_directory(folder);
            }
            if let Some(path) = dialog.pick_folder() {
                self.scan(path, ctx.clone());
            }
        } else if modal.inner.0 || modal.should_close() {
            self.open = false;
        }
        if modal.inner.1.is_some() {
            self.error = None;
        }
        modal.inner.1
    }

    fn contents(&mut self, ui: &mut Ui) -> Option<HistoryPair> {
        let (Some(history), Some(folder)) = (&self.history, &self.folder) else {
            return None;
        };
        let warnings = self
            .timeline
            .as_ref()
            .map_or(&history.warnings, |timeline| &timeline.warnings);
        if !warnings.is_empty() {
            ui.collapsing(format!("Backup warnings ({})", warnings.len()), |ui| {
                for warning in warnings {
                    ui.label(warning);
                }
            });
        }
        if history.snapshots.is_empty() {
            ui.label("No dated backups with supported model files were found.");
            return None;
        }
        let old_snapshot = self.seed_snapshot;
        let old_model = self.seed_model;
        let duplicate_dates = history
            .snapshots
            .windows(2)
            .any(|pair| pair[0].date == pair[1].date);
        let snapshot_label = |index: usize| {
            let snapshot = &history.snapshots[index];
            if duplicate_dates {
                let directory = snapshot
                    .directory
                    .strip_prefix(folder)
                    .unwrap_or(&snapshot.directory);
                format!("{} · {}", snapshot.date, directory.display())
            } else {
                snapshot.date.clone()
            }
        };
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label("Starting backup")
                .selected_text(snapshot_label(self.seed_snapshot))
                .show_ui(ui, |ui| {
                    for (index, snapshot) in history.snapshots.iter().enumerate().rev() {
                        if !snapshot.models.is_empty() {
                            ui.selectable_value(
                                &mut self.seed_snapshot,
                                index,
                                snapshot_label(index),
                            );
                        }
                    }
                });
            if self.seed_snapshot != old_snapshot {
                self.seed_model = only_model(history, self.seed_snapshot);
            }
            let models = &history.snapshots[self.seed_snapshot].models;
            let label = self
                .seed_model
                .map(|index| model_label(folder, &models[index]))
                .unwrap_or_else(|| "Choose a model".into());
            egui::ComboBox::from_label("Model")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (index, model) in models.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.seed_model,
                            Some(index),
                            model_label(folder, model),
                        );
                    }
                });
        });
        if self.seed_snapshot != old_snapshot || self.seed_model != old_model {
            self.selections.clear();
            self.trace();
        }
        let (Some(timeline), Some(folder)) = (&self.timeline, &self.folder) else {
            return None;
        };
        ui.checkbox(&mut self.show_runtime, "Show runtime changes");
        if review_matches(ui, timeline, folder, &mut self.selections) {
            self.trace();
            ui.ctx().request_repaint();
            return None;
        }
        ui.separator();
        ui.heading("Adjacent backup comparisons");
        if timeline.changes.is_empty() {
            ui.label("No adjacent pair is confirmed yet.");
        }
        timeline
            .changes
            .iter()
            .enumerate()
            .find_map(|(index, change)| {
                ui.push_id(index, |ui| show_pair(ui, change, folder, self.show_runtime))
                    .inner
            })
    }
}

fn model_label(folder: &Path, model: &BackupModel) -> String {
    let source = model.label_under(folder);
    if model.name.is_empty() {
        source
    } else {
        format!("{} · {source}", model.name)
    }
}

fn only_model(history: &BackupHistory, snapshot: usize) -> Option<usize> {
    match history.snapshots.get(snapshot)?.models.as_slice() {
        [_] => Some(0),
        _ => None,
    }
}

fn review_matches(
    ui: &mut Ui,
    timeline: &Timeline,
    folder: &Path,
    selections: &mut BTreeMap<usize, usize>,
) -> bool {
    let mut changed = false;
    let needs_review = timeline
        .snapshots
        .iter()
        .any(|snapshot| matches!(snapshot.status, MatchStatus::Ambiguous));
    ui.collapsing("Snapshot matches", |ui| {
        for snapshot in &timeline.snapshots {
            match snapshot.status {
                MatchStatus::Matched => {
                    if let Some(model) = &snapshot.model {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "{} · {}",
                                snapshot.date,
                                model_label(folder, model)
                            ));
                            if selections.contains_key(&snapshot.snapshot_index)
                                && ui
                                    .push_id(snapshot.snapshot_index, |ui| {
                                        ui.button("Undo choice").clicked()
                                    })
                                    .inner
                            {
                                selections.remove(&snapshot.snapshot_index);
                                changed = true;
                            }
                        });
                    }
                }
                MatchStatus::Missing => {
                    ui.label(format!("{} · No match", snapshot.date));
                }
                MatchStatus::Ambiguous => {}
            }
        }
    });
    if needs_review {
        ui.heading("Confirm model matches");
        for snapshot in &timeline.snapshots {
            if !matches!(snapshot.status, MatchStatus::Ambiguous) {
                continue;
            }
            ui.label(&snapshot.date);
            for candidate in &snapshot.candidates {
                let clicked = ui
                    .push_id((snapshot.snapshot_index, candidate.model_index), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let confirm = ui.button(model_label(folder, &candidate.model));
                            ui.label(candidate.evidence.join(", "));
                            confirm.clicked()
                        })
                        .inner
                    })
                    .inner;
                if clicked {
                    selections.insert(snapshot.snapshot_index, candidate.model_index);
                    changed = true;
                }
            }
        }
    }
    changed
}

fn show_pair(
    ui: &mut Ui,
    change: &TimelineChange,
    folder: &Path,
    show_runtime: bool,
) -> Option<HistoryPair> {
    let runtime = change
        .differences
        .iter()
        .filter(|difference| is_runtime_difference(difference))
        .count();
    let settings = change.differences.len() - runtime;
    let summary = match (settings, runtime, show_runtime) {
        (0, 0, _) => "No changes".into(),
        (0, _, false) => "Runtime changes hidden".into(),
        (_, 0, _) | (_, _, false) => change_count(settings),
        (_, _, true) => format!("{} · {runtime} runtime", change_count(settings)),
    };
    let clicked = ui
        .horizontal_wrapped(|ui| {
            let clicked = ui
                .button(format!(
                    "Open {} → {}",
                    change.earlier_date, change.later_date
                ))
                .on_hover_text(format!(
                    "Open in Differences\n{}\n{}",
                    change.earlier.label_under(folder),
                    change.later.label_under(folder),
                ))
                .clicked();
            ui.label(summary);
            clicked
        })
        .inner;
    if change.earlier_date == change.later_date {
        ui.label(format!(
            "{} → {}",
            model_label(folder, &change.earlier),
            model_label(folder, &change.later),
        ));
    }
    clicked.then(|| HistoryPair {
        earlier: change.earlier.clone(),
        later: change.later.clone(),
        earlier_date: change.earlier_date.clone(),
        later_date: change.later_date.clone(),
        show_runtime,
    })
}

fn change_count(count: usize) -> String {
    let noun = if count == 1 { "change" } else { "changes" };
    format!("{count} setting {noun}")
}
