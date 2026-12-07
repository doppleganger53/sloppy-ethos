use crate::backup_history::{BackupBrowser, HistoryPair};
use crate::desktop_tools::Tools;
use crate::fleet_search::{FleetSearch, OpenFleetModel};
use crate::sensor_management::{labeled_input, SensorManagement, Update};
use crate::sensor_table::SensorQuery;
use crate::session::{section_label, Row, Session, Target, View};
use eframe::egui::{self, Key, Modifiers, Ui};
use ethos_model::zip_model_members;
use std::path::{Path, PathBuf};

const PAGE_SIZE: usize = 32;
const SENSOR_WIDTHS: [f32; 4] = [0.36, 0.15, 0.18, 0.31];
const SENSOR_TABLE_WIDTH: f32 = 740.0;

pub fn run(paths: Vec<PathBuf>, advanced: bool) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 680.0])
            .with_min_inner_size([360.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ETHOS Model Inspector",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(Desktop::new(&paths, advanced)))
        }),
    )
    .map_err(|e| e.to_string())
}

struct CellEdit {
    slot: usize,
    column: usize,
    value: String,
    focus: bool,
    error: Option<String>,
}

enum IdAction {
    Group(usize),
    Single(usize, usize),
    Stage,
    Cancel,
}

struct ArchivePicker {
    path: PathBuf,
    members: Vec<String>,
    selected: Option<usize>,
    earlier: bool,
    error: Option<String>,
}

struct Desktop {
    cell: Option<CellEdit>,
    session: Session,
    backup_history: BackupBrowser,
    fleet_search: FleetSearch,
    archive_picker: Option<ArchivePicker>,
    history_dates: Option<(String, String)>,
    tools: Tools,
    management: SensorManagement,
    sensor_query: SensorQuery,
    focused_sensor: Option<Target>,
    preview_warnings: Result<Vec<String>, String>,
    discard_review: bool,
    view: View,
    filter: String,
    rows: Vec<Row>,
    page: usize,
    selected: Option<usize>,
    focus_editor: bool,
    focus_row: bool,
    physical: String,
    application: String,
    message: String,
    error: bool,
}

impl Desktop {
    fn new(paths: &[PathBuf], advanced: bool) -> Self {
        let mut app = Self {
            cell: None,
            session: Session::default(),
            backup_history: BackupBrowser::default(),
            fleet_search: FleetSearch::default(),
            archive_picker: None,
            history_dates: None,
            tools: Tools::default(),
            management: SensorManagement::default(),
            sensor_query: SensorQuery::default(),
            focused_sensor: None,
            preview_warnings: Ok(Vec::new()),
            discard_review: false,
            view: if advanced {
                View::ManageSensors
            } else {
                View::Settings(None)
            },
            filter: String::new(),
            rows: Vec::new(),
            page: 0,
            selected: None,
            focus_editor: false,
            focus_row: false,
            physical: String::new(),
            application: String::new(),
            message: String::new(),
            error: false,
        };
        let result = match paths {
            [] => Ok(()),
            [current] => app.open(current, None),
            [earlier, current] => app.open(current, Some(earlier)),
            _ => Err(
                "Open one current model or an earlier backup followed by the current model.".into(),
            ),
        };
        app.report(result);
        app
    }

    fn report(&mut self, result: Result<(), String>) {
        if let Err(message) = result {
            self.message = message;
            self.error = true;
        }
    }

    fn inform(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.error = false;
    }

    fn open(&mut self, current: &Path, earlier: Option<&Path>) -> Result<(), String> {
        self.session.open(current, earlier)?;
        self.show_opened_model();
        Ok(())
    }

    fn show_opened_model(&mut self) {
        self.history_dates = None;
        self.reset_model_controls();
        if self.view == View::ManageSensors && self.session.can_edit() {
            self.navigate(View::ManageSensors);
        } else if self.session.backup.is_some() {
            self.navigate(View::Differences(None));
        } else {
            self.navigate(View::Settings(None));
        }
    }

    fn open_history_pair(&mut self, pair: HistoryPair) -> Result<(), String> {
        self.session
            .open_history_pair(&pair.earlier, &pair.later, pair.show_runtime)?;
        self.history_dates = Some((pair.earlier_date, pair.later_date));
        self.reset_model_controls();
        self.navigate(View::Differences(None));
        self.backup_history.open = false;
        Ok(())
    }

    fn open_fleet_model(&mut self, request: OpenFleetModel) -> Result<(), String> {
        self.session.open_fleet_model(&request.model)?;
        self.history_dates = None;
        self.reset_model_controls();
        if self.session.can_edit() {
            if let Some(slot) = request.focus_slot {
                self.show_current_sensor(slot);
            } else {
                self.navigate(View::ManageSensors);
            }
        } else {
            self.navigate(View::Settings(Some("Telemetry".into())));
            if let Some(slot) = request.focus_slot {
                let prefix = format!("telemetry.sensors[{slot}].");
                let index = [
                    format!("{prefix}application_id"),
                    format!("{prefix}physical_id"),
                    format!("{prefix}name"),
                ]
                .into_iter()
                .find_map(|path| {
                    self.rows
                        .iter()
                        .position(|row| row.target.as_ref() == Some(&Target::Field(path.clone())))
                });
                if let Some(index) = index {
                    self.select(index, false);
                }
            }
        }
        self.fleet_search.open = false;
        Ok(())
    }

    fn reset_model_controls(&mut self) {
        self.tools = Tools::default();
        self.management = SensorManagement::default();
        self.sensor_query = SensorQuery::default();
        self.focused_sensor = None;
        self.discard_review = false;
    }

    fn navigate(&mut self, view: View) {
        self.management.end_group();
        self.cell = None;
        self.view = view;
        if self.view == View::ManageSensors {
            self.management.sync_checked(&self.session);
        }
        self.filter.clear();
        self.inform("");
        self.refresh();
    }

    fn refresh(&mut self) {
        self.cell = None;
        let search = if self.view == View::ManageSensors {
            ""
        } else {
            &self.filter
        };
        self.rows = self.session.rows(&self.view, search);
        if self.view == View::Staged && self.session.has_edits() {
            self.preview_warnings = self.session.export_warnings();
        } else {
            self.preview_warnings = Ok(Vec::new());
        }
        self.page = 0;
        self.selected = None;
        if self.view == View::ManageSensors {
            self.sensor_query.apply(&mut self.rows);
            self.selected = self.focused_sensor.as_ref().and_then(|target| {
                self.rows
                    .iter()
                    .position(|row| row.target.as_ref() == Some(target))
            });
        }
        self.focus_editor = false;
        self.focus_row = false;
    }

    fn select(&mut self, index: usize, edit: bool) {
        self.selected = Some(index);
        if self.view == View::ManageSensors {
            self.focused_sensor = self.rows[index].target.clone();
        } else {
            self.page = index / PAGE_SIZE;
        }
        self.focus_editor = edit;
        self.focus_row = !edit;
        self.inform("");
        if let Some(Target::Sensor(slot)) = &self.rows[index].target {
            if let Some((physical, application)) = self.session.ids(*slot) {
                self.physical = format!("{physical:02X}");
                self.application = format!("{application:04X}");
            }
        }
    }

    fn confirm_discard(&self, frame: &eframe::Frame) -> bool {
        !self.session.unsaved
            || confirm(
                frame,
                "Discard staged changes?",
                "Continuing will discard the unsaved edits to this model.",
            )
    }

    fn file_row(&mut self, ui: &mut Ui, frame: &eframe::Frame, earlier: bool, shortcut: bool) {
        let (label, title, opened) = if earlier {
            (
                "Compare earlier backup…",
                "Choose the earlier backup to compare",
                self.session.backup.as_ref(),
            )
        } else {
            (
                "Open current model…",
                "Choose the current model",
                self.session.current.as_ref(),
            )
        };
        let enabled = !earlier
            || (self.session.current.is_some() && self.session.history_show_runtime.is_none());
        let clicked = ui
            .horizontal_wrapped(|ui| {
                let button = ui.add_enabled(enabled, egui::Button::new(label));
                if let Some(opened) = opened {
                    let filename = opened
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let path = opened.path.display();
                    if let Some(member) = &opened.archive_member {
                        ui.label(format!("{filename} · {member}"))
                            .on_hover_text(format!("{path}\n{member}"));
                    } else {
                        ui.label(filename).on_hover_text(path.to_string());
                    }
                }
                button.clicked()
            })
            .inner;
        if !(enabled && (shortcut || clicked)) {
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title(title)
            .add_filter("ETHOS model or ZIP archive", &["bin", "zip"]);
        if let Some(folder) = opened
            .or(self.session.current.as_ref())
            .and_then(|m| m.path.parent())
        {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            let result = if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
            {
                self.choose_archive(path, earlier)
            } else if earlier {
                self.session
                    .compare_backup(&path, None)
                    .map(|()| self.navigate(View::Differences(None)))
            } else if self.confirm_discard(frame) {
                self.open(&path, None)
            } else {
                return;
            };
            self.report(result);
        }
    }

    fn choose_archive(&mut self, path: PathBuf, earlier: bool) -> Result<(), String> {
        let members = zip_model_members(&path).map_err(|error| error.to_string())?;
        self.archive_picker = Some(ArchivePicker {
            path,
            selected: (members.len() == 1).then_some(0),
            members,
            earlier,
            error: None,
        });
        Ok(())
    }

    fn open_archive_selection(
        &mut self,
        path: &Path,
        member: &str,
        earlier: bool,
    ) -> Result<(), String> {
        if earlier {
            self.session.compare_backup(path, Some(member))?;
            self.navigate(View::Differences(None));
        } else {
            self.session.open_archive_model(path, member)?;
            self.show_opened_model();
        }
        Ok(())
    }

    fn show_archive_picker(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(mut picker) = self.archive_picker.take() else {
            return;
        };
        let (title, action) = if picker.earlier {
            ("Choose earlier backup from ZIP", "Compare backup")
        } else {
            ("Choose current model from ZIP", "Open model")
        };
        let modal = egui::Modal::new(egui::Id::unique("archive_picker")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).clamp(100.0, 650.0));
            ui.heading(title);
            ui.label(picker.path.display().to_string());
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 200.0).max(80.0))
                .show(ui, |ui| {
                    for (index, member) in picker.members.iter().enumerate() {
                        if ui
                            .add(
                                egui::Button::selectable(picker.selected == Some(index), member)
                                    .wrap(),
                            )
                            .clicked()
                        {
                            picker.selected = Some(index);
                            picker.error = None;
                        }
                    }
                });
            if let Some(error) = &picker.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.horizontal(|ui| {
                let open = ui
                    .add_enabled(picker.selected.is_some(), egui::Button::new(action))
                    .clicked();
                (open, ui.button("Cancel").clicked())
            })
            .inner
        });
        let (open, cancel) = modal.inner;
        if cancel || modal.should_close() {
            return;
        }
        if let Some(index) = picker.selected.filter(|_| open) {
            if picker.earlier || self.confirm_discard(frame) {
                match self.open_archive_selection(
                    &picker.path,
                    &picker.members[index],
                    picker.earlier,
                ) {
                    Ok(()) => {
                        ctx.request_repaint();
                        return;
                    }
                    Err(error) => picker.error = Some(error),
                }
            }
        }
        self.archive_picker = Some(picker);
    }

    fn navigation(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let has_current = self.session.current.is_some();
            let can_edit = self.session.can_edit();
            for (view, label, is_active, enabled) in [
                (
                    View::Settings(None),
                    "Model settings",
                    matches!(self.view, View::Settings(_)),
                    has_current,
                ),
                (
                    View::Differences(None),
                    "Differences",
                    matches!(self.view, View::Differences(_)),
                    self.session.backup.is_some(),
                ),
                (
                    View::ManageSensors,
                    "Manage sensors",
                    self.view == View::ManageSensors,
                    can_edit,
                ),
                (
                    View::Staged,
                    "Preview edits",
                    self.view == View::Staged,
                    can_edit,
                ),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::selectable(is_active, label))
                    .clicked()
                {
                    self.navigate(view);
                }
            }
        });
    }

    fn filters(&mut self, ui: &mut Ui, focus: bool) {
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Filter");
            let response = ui
                .add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .desired_width((ui.available_width() - 8.0).clamp(50.0, 260.0)),
                )
                .labelled_by(label.id);
            if focus {
                response.request_focus();
                response.scroll_to_me(None);
            }
            if response.changed() {
                self.refresh();
            }
            let choice = match &self.view {
                View::Settings(section) | View::Differences(section) => Some(section.clone()),
                _ => None,
            };
            if let Some(section) = choice {
                let diff = matches!(self.view, View::Differences(_));
                let mut selected = section.clone();
                egui::ComboBox::from_label("Section")
                    .selected_text(
                        section
                            .as_deref()
                            .map(section_label)
                            .unwrap_or("All sections"),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut selected, None, "All sections");
                        for s in self.session.sections(diff) {
                            ui.selectable_value(&mut selected, Some(s.clone()), section_label(&s));
                        }
                    });
                if selected != section {
                    self.view = if diff {
                        View::Differences(selected)
                    } else {
                        View::Settings(selected)
                    };
                    self.refresh();
                }
            }
        });
    }

    fn save(&mut self, frame: &eframe::Frame) -> Result<(), String> {
        let warnings = self.session.export_warnings()?;
        if !warnings.is_empty() && !confirm(frame, "Save with telemetry warnings?", &format!("{}\n\nDuplicate keys can prevent sensors from working as intended. Save a copy anyway?", warnings.join("\n"))) {
            return Ok(());
        }
        let mut chooser = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title("Save repaired model as a new file")
            .add_filter("ETHOS model", &["bin"]);
        if let Some(path) = self.session.current.as_ref().map(|m| &m.path) {
            if let Some(folder) = path.parent() {
                chooser = chooser.set_directory(folder);
            }
            if let Some(stem) = path.file_stem() {
                chooser = chooser.set_file_name(format!("{}-repaired.bin", stem.to_string_lossy()));
            }
        }
        if let Some(mut output) = chooser.save_file() {
            if output.extension().is_none() {
                output.set_extension("bin");
            }
            self.session.save(&output, !warnings.is_empty())?;
            self.inform(format!("Verified copy saved to {}", output.display()));
        }
        Ok(())
    }

    fn actions(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        if self.view == View::ManageSensors {
            if let Some(update) = self.management.show(ui, &mut self.session, &self.rows) {
                match update {
                    Ok(Update::Notice(message)) => self.inform(message),
                    Ok(Update::RestoreRow) => {
                        if let Some(index) = self.selected.or_else(|| {
                            self.rows.iter().position(|r| {
                                r.target
                                    .as_ref()
                                    .is_some_and(|t| self.management.checked.contains(t))
                            })
                        }) {
                            self.select(index, false);
                        }
                        ui.ctx().request_repaint();
                    }
                    Ok(Update::Changed { message, reveal }) => {
                        self.refresh_management(reveal);
                        self.inform(message);
                    }
                    Err(error) => self.report(Err(error)),
                }
            }
            let row = self.selected.and_then(|i| self.rows.get(i));
            if let Some(row) = row {
                ui.label(format!("Focused sensor: {}", row.cells[0]));
            }
            if self.cell.is_some() {
                ui.strong("Editing 1 sensor · Enter to stage · Esc to cancel");
            } else if !self.management.group_active() {
                ui.label("Click a sensor name to edit matching IDs. Click an ID to edit one sensor. Check rows to copy or delete.");
            }
            return;
        }
        let selected = self.selected.and_then(|index| self.rows.get(index));
        let target = selected.and_then(|row| row.target.clone());
        let cells = selected.map(|row| row.cells.clone());
        let focus_editor = std::mem::take(&mut self.focus_editor);
        if let Some(cells) = cells {
            ui.strong(&cells[0]);
            if matches!(self.view, View::Differences(_)) {
                if let Some(slot) = target.as_ref().and_then(Target::sensor_slot) {
                    ui.label(format!(
                        "Earlier backup: {}   Current model: {}",
                        cells[1], cells[2]
                    ));
                    if self.session.can_edit() && ui.button("Show in Manage sensors").clicked() {
                        self.show_current_sensor(slot);
                        ui.ctx().request_repaint();
                        return;
                    }
                }
            }
            match target.as_ref() {
                Some(Target::Sensor(slot))
                    if self.session.ids(*slot).is_some() && self.view != View::Staged =>
                {
                    let (phys, app) = self.session.id_permissions(*slot);
                    ui.horizontal_wrapped(|ui| {
                        let physical = labeled_input(ui, "Physical ID (hex)", &mut self.physical, phys, 65.0);
                        let application = labeled_input(ui, "Application ID (hex)", &mut self.application, app, 65.0);
                        if focus_editor {
                            if app && (!phys || cells[0].ends_with(".application_id")) {
                                application.request_focus();
                            } else if phys {
                                physical.request_focus();
                            }
                        }
                        if ui
                            .add_enabled(phys || app, egui::Button::new("Stage change"))
                            .clicked()
                        {
                            let result =
                                self.session.stage(*slot, &self.physical, &self.application);
                            if result.is_ok() {
                                self.inform(if self.session.has_edits() {
                                    format!("Staged edits: {}. Choose Preview edits to review the copy.", self.session.staged_count())
                                } else {
                                    "The IDs match the current model. No edits are staged.".into()
                                });
                            }
                            self.report(result);
                        }
                    });
                }
                Some(Target::Field(path)) if matches!(self.view, View::Settings(_)) => {
                    if let Some(field) = self.session.field(path) {
                        ui.label(self.session.field_help(field));
                    }
                    let inspect = ui.button("Inspect bytes");
                    if focus_editor {
                        inspect.request_focus();
                    }
                    if inspect.clicked() {
                        self.navigate(View::Bytes(path.clone()));
                    }
                }
                _ if cells[3] == "Ambiguous" => {
                    ui.label("Several sensors match this comparison. Their individual changes cannot be assigned to a current sensor.");
                }
                _ => {}
            }
        }

        if self.view == View::Staged {
            match &self.preview_warnings {
                Ok(warnings) => {
                    for warning in warnings {
                        ui.label(warning);
                    }
                }
                Err(reason) => {
                    ui.label(format!("Saving is blocked: {reason}"));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.session.has_edits() && self.preview_warnings.is_ok(), egui::Button::new("Save copy…"))
                    .clicked()
                {
                    let result = self.save(frame);
                    self.report(result);
                }
                if let Some(target) = &target {
                    if ui
                        .add_enabled(
                            self.session.has_edit(target),
                            egui::Button::new("Undo selected edit"),
                        )
                        .clicked()
                    {
                        self.session.remove(target);
                        self.refresh();
                        self.inform("Selected edit removed.");
                    }
                }
                let discard = ui.add_enabled(self.session.has_edits(), egui::Button::new("Discard all staged edits…"));
                if discard.clicked() { self.discard_review = true; }
                if self.discard_review {
                    let modal = egui::Modal::new(egui::Id::unique("discard_staged")).show(ui.ctx(), |ui| {
                        ui.set_width((ui.ctx().content_rect().width() - 50.0).clamp(90.0, 420.0));
                        ui.heading("Discard all staged edits?");
                        ui.label("Restore the opened model and discard the staged ID changes, added or pasted sensors, deletions and incomplete drafts? Saved files stay on disk.");
                        ui.horizontal_wrapped(|ui| {
                            let cancel = ui.button("Keep edits");
                            if discard.clicked() { cancel.request_focus(); }
                            (cancel.clicked(), ui.button("Discard edits").clicked())
                        }).inner
                    });
                    if modal.inner.1 {
                        self.session.discard_edits();
                        self.management = SensorManagement::default();
                        self.refresh();
                        self.inform("All staged edits discarded. The opened files are still available.");
                    }
                    if modal.inner.0 || modal.inner.1 || modal.should_close() {
                        self.discard_review = false;
                        discard.request_focus();
                    }
                }
            });
        }
    }

    fn refresh_management(&mut self, reveal: bool) {
        let old_index = self.selected.unwrap_or(0);
        let old_target = self
            .selected
            .and_then(|i| self.rows.get(i))
            .and_then(|r| r.target.clone());
        self.refresh();
        if reveal
            && self
                .management
                .checked
                .iter()
                .any(|t| !self.rows.iter().any(|r| r.target.as_ref() == Some(t)))
        {
            self.sensor_query.clear_filters();
            self.refresh();
        }
        let wanted = if reveal {
            self.management.checked.first()
        } else {
            old_target.as_ref()
        };
        if !self.rows.is_empty() {
            let index = wanted
                .and_then(|t| self.rows.iter().position(|r| r.target.as_ref() == Some(t)))
                .unwrap_or(old_index.min(self.rows.len() - 1));
            self.select(index, false);
        }
    }

    fn edit_ids(&mut self, action: IdAction) {
        match action {
            IdAction::Group(index) => {
                self.cell = None;
                self.management.end_group();
                self.select(index, false);
                if let Some(Target::Sensor(slot)) = self.rows[index].target {
                    if self.rows[index].editable_ids.contains(&true) {
                        self.management.start_group(&self.session, slot);
                        self.focus_row = false;
                    }
                }
            }
            IdAction::Single(index, column) => {
                self.management.end_group();
                self.select(index, false);
                self.focus_row = false;
                let row = &self.rows[index];
                if let Some(Target::Sensor(slot)) = row.target {
                    self.cell = Some(CellEdit {
                        slot,
                        column,
                        value: row.cells[column].clone(),
                        focus: true,
                        error: None,
                    });
                }
            }
            IdAction::Cancel => self.cell = None,
            IdAction::Stage => {
                let Some(edit) = &mut self.cell else { return };
                let Some((physical, application)) = self.session.ids(edit.slot) else {
                    return;
                };
                let mut values = [format!("{physical:02X}"), format!("{application:04X}")];
                values[edit.column - 1] = edit.value.clone();
                if let Err(error) = self.session.stage(edit.slot, &values[0], &values[1]) {
                    edit.error = Some(error);
                    edit.focus = true;
                    return;
                }
                let slot = edit.slot;
                self.refresh();
                self.focus_row = self.selected.is_some();
                self.inform(if self.session.has_edit(&Target::Sensor(slot)) {
                    format!(
                        "Updated sensor [{slot}] only. Review staged changes in Preview edits."
                    )
                } else {
                    format!(
                        "Sensor [{slot}] IDs match the opened model. No edit is staged for this sensor."
                    )
                });
            }
        }
    }

    fn show_finding(&mut self, path: &str) {
        match self.session.finding_target(path) {
            Some(Target::Sensor(slot)) => self.show_current_sensor(slot),
            Some(Target::Field(field)) => {
                let section = self.session.field(&field).map(|f| f.section.clone());
                self.navigate(View::Settings(section));
                if let Some(index) = self.rows.iter().position(|row| row.cells[0] == field) {
                    self.select(index, false);
                }
            }
            _ => self.inform(format!("No decoded row is available for {path}.")),
        }
    }

    fn show_current_sensor(&mut self, slot: usize) {
        self.focused_sensor = Some(Target::Sensor(slot));
        self.navigate(View::ManageSensors);
        if self.selected.is_none() && self.sensor_query.has_filters() {
            self.sensor_query.clear_filters();
            self.refresh();
            self.inform("Cleared column filters to show the matched current sensor.");
        }
        self.focus_row = self.selected.is_some();
    }

    fn sensor_header(&mut self, ui: &mut Ui, focus_filter: bool) {
        let labels = View::ManageSensors.columns();
        let mut sort = None;
        let mut changed = false;
        let mut column = |ui: &mut Ui, index: usize| {
            let label = labels[index];
            let active = self.sensor_query.sort.filter(|(col, _)| *col == index);
            let (direction, description) = match active {
                Some((_, true)) => (" (asc)", "Sorted ascending. Activate to sort descending."),
                Some((_, false)) => (
                    " (desc)",
                    "Sorted descending. Activate to restore sensor slot order.",
                ),
                None => ("", "Activate to sort ascending."),
            };
            let button = ui
                .add(
                    egui::Button::selectable(active.is_some(), format!("{label}{direction}"))
                        .wrap(),
                )
                .accessible_name(format!("Sort by {label}"))
                .on_hover_text(description);
            ui.ctx()
                .accesskit_node_builder(button.id, |node| node.set_description(description));
            if button.clicked() {
                sort = Some(index);
            }
            let edit = ui
                .add(
                    egui::TextEdit::singleline(&mut self.sensor_query.filters[index])
                        .hint_text("Filter")
                        .desired_width(ui.available_width()),
                )
                .accessible_name(format!("Filter {label}"));
            if index == 0 && focus_filter {
                edit.request_focus();
            }
            changed |= edit.changed();
        };
        if ui.available_width() >= SENSOR_TABLE_WIDTH {
            columns(ui, SENSOR_WIDTHS, column);
        } else {
            for first in [0, 2] {
                ui.columns(2, |pair| {
                    column(&mut pair[0], first);
                    column(&mut pair[1], first + 1);
                });
            }
        }
        if let Some(index) = sort {
            self.sensor_query.toggle_sort(index);
            changed = true;
        }
        if changed {
            self.refresh();
        }
        ui.horizontal_wrapped(|ui| {
            let n = self.rows.len();
            ui.label(format!("{n} {}", if n == 1 { "row" } else { "rows" }));
            if ui
                .add_enabled(
                    self.sensor_query.has_filters(),
                    egui::Button::new("Clear filters"),
                )
                .clicked()
            {
                self.sensor_query.clear_filters();
                self.refresh();
            }
        });
    }

    fn controls(
        &mut self,
        ui: &mut Ui,
        frame: &eframe::Frame,
        open: bool,
        compare: bool,
        focus_filter: bool,
    ) {
        self.file_row(ui, frame, false, open);
        self.file_row(ui, frame, true, compare);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Backup history…").clicked() {
                self.backup_history.open = true;
            }
            if ui.button("Find S.Port ID…").clicked() {
                self.fleet_search.open = true;
            }
        });
        self.navigation(ui);
        ui.separator();
        if self.session.current.is_some() {
            ui.heading(self.view.title());
            if let Some((earlier, later)) = &self.history_dates {
                ui.label(format!("Backup history · {earlier} → {later} · Read only"));
            } else if !self.session.can_edit() {
                let archived = self
                    .session
                    .current
                    .as_ref()
                    .is_some_and(|current| current.archive_member.is_some());
                ui.label(if archived {
                    "Archived models open in read-only mode."
                } else {
                    "This model opens in read-only mode."
                });
            }
            if let (View::Differences(section), Some(show_runtime)) =
                (&mut self.view, &mut self.session.history_show_runtime)
            {
                if ui.checkbox(show_runtime, "Show runtime changes").changed() {
                    self.backup_history.show_runtime = *show_runtime;
                    *section = None;
                    self.refresh();
                }
            }
            if self.view != View::ManageSensors {
                self.filters(ui, focus_filter);
            }
            self.actions(ui, frame);
            let selected = self
                .selected
                .and_then(|i| self.rows.get(i))
                .and_then(|row| row.target.as_ref());
            if let Some(path) = self.tools.show(ui, frame, &self.session, selected) {
                self.show_finding(&path);
                ui.ctx().request_repaint();
            }
        } else {
            ui.label(if self.view == View::ManageSensors {
                "Open a current model to manage its telemetry sensors."
            } else {
                "Open the current model, then choose its earlier backup to see what changed."
            });
        }
        if !self.message.is_empty() {
            if self.error {
                ui.colored_label(ui.visuals().error_fg_color, &self.message);
            } else {
                ui.label(&self.message);
            }
        }
        if self.session.current.is_some() {
            let warnings = self.session.warnings();
            if !warnings.is_empty() {
                ui.collapsing(format!("Model warnings ({})", warnings.len()), |ui| {
                    for warning in warnings {
                        ui.label(warning);
                    }
                });
            }
        }
    }

    fn results(&mut self, ui: &mut Ui) {
        let count = self.rows.len();
        let sensors = self.view == View::ManageSensors;
        if count == 0 {
            ui.label(if sensors && self.sensor_query.has_filters() { "No sensors match these filters." } else if !self.filter.is_empty() { "No rows match this filter." } else { match self.view {
                View::Differences(_) => "No decoded differences.",
                View::Staged => "No staged edits. Select a telemetry sensor or a changed telemetry ID to stage a repair.",
                View::ManageSensors => "No sensors in this model.",
                _ => "No rows in this view.",
            }});
            return;
        }
        let start = if sensors { 0 } else { self.page * PAGE_SIZE };
        let end = if sensors {
            count
        } else {
            (start + PAGE_SIZE).min(count)
        };
        let mut new_page = self.page;
        if !sensors {
            ui.horizontal_wrapped(|ui| {
                if count > PAGE_SIZE {
                    ui.label(format!("{}–{end} of {count} rows", start + 1));
                    if ui
                        .add_enabled(start > 0, egui::Button::new("Previous"))
                        .clicked()
                    {
                        new_page -= 1;
                    }
                    if ui
                        .add_enabled(end < count, egui::Button::new("Next"))
                        .clicked()
                    {
                        new_page += 1;
                    }
                } else {
                    ui.label(format!(
                        "{count} {}",
                        if count == 1 { "row" } else { "rows" }
                    ));
                }
            });
        }
        if new_page != self.page {
            self.page = new_page;
            self.selected = None;
            ui.ctx().request_repaint();
            return;
        }
        let headings = if matches!(self.view, View::Differences(_)) {
            ["Field", "Earlier backup", "Current model", "Change"]
        } else {
            self.view.columns()
        };
        let wide = ui.available_width() >= SENSOR_TABLE_WIDTH;
        let widths = if sensors {
            SENSOR_WIDTHS
        } else {
            [0.43, 0.21, 0.21, 0.15]
        };
        let mut selection = None;
        let mut toggle = None;
        let mut id_action = None;
        let mut focused = None;
        let mut dependency = None;
        self.focus_row |= self.tools.take_row_focus();
        let modal = self.archive_picker.is_some() || ui.memory(|m| m.top_modal_layer().is_some());
        let restore_focus = !modal && std::mem::take(&mut self.focus_row);
        for index in start..end {
            let row = &self.rows[index];
            let starts_section = index == start || row.section != self.rows[index - 1].section;
            if starts_section {
                if let Some(section) = &row.section {
                    ui.strong(if section == "File" {
                        "File metadata"
                    } else {
                        section_label(section)
                    });
                }
                if wide && !sensors {
                    columns(ui, widths, |ui, col| {
                        ui.strong(headings[col]);
                    });
                    ui.separator();
                }
            }
            let accessible_name = || {
                row.cells
                    .iter()
                    .zip(headings)
                    .filter(|(_, label)| !label.is_empty())
                    .map(|(value, label)| format!("{label}: {value}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut field_button = |ui: &mut Ui, id_action: &mut Option<IdAction>| {
                let id = match (sensors, &row.target) {
                    (true, Some(Target::Sensor(slot))) => {
                        egui::Id::unique(("inspector_sensor", *slot))
                    }
                    (true, Some(Target::Draft(id))) => egui::Id::unique(("inspector_draft", *id)),
                    _ => egui::Id::unique(("inspector_result", index)),
                };
                let (response, inspect) = ui
                    .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
                        if sensors {
                            let mut checked = row
                                .target
                                .as_ref()
                                .is_some_and(|t| self.management.checked.contains(t));
                            ui.horizontal_top(|ui| {
                                let check = ui
                                    .checkbox(&mut checked, "")
                                    .accessible_name(accessible_name())
                                    .on_hover_text("Check this sensor for copy or deletion");
                                let inspect = ui
                                    .add(
                                        egui::Button::selectable(
                                            row.target
                                                .as_ref()
                                                .is_some_and(|t| self.management.editing(t)),
                                            &row.cells[0],
                                        )
                                        .wrap(),
                                    )
                                    .accessible_name(if row.editable_ids.contains(&true) {
                                        format!("Edit matching IDs for {}", row.cells[0])
                                    } else {
                                        format!("Inspect {}", row.cells[0])
                                    });
                                (check, Some(inspect))
                            })
                            .inner
                        } else {
                            (
                                ui.add(
                                    egui::Button::selectable(
                                        self.selected == Some(index),
                                        &row.cells[0],
                                    )
                                    .wrap(),
                                )
                                .accessible_name(accessible_name()),
                                None,
                            )
                        }
                    })
                    .inner;
                if response.clicked() {
                    if sensors {
                        toggle = row.target.clone();
                    }
                    selection = Some((index, !sensors));
                }
                if inspect.as_ref().is_some_and(|r| r.clicked()) {
                    *id_action = Some(IdAction::Group(index));
                    selection = Some((index, false));
                }
                if restore_focus && self.selected == Some(index) {
                    response.request_focus();
                    response.scroll_to_me(None);
                }
                let response = inspect
                    .as_ref()
                    .filter(|r| r.has_focus())
                    .unwrap_or(&response);
                if !modal && response.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            response.id,
                            egui::EventFilter {
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                    ui.input_mut(|i| {
                        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                            selection = Some((index.saturating_sub(1), false));
                        } else if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                            selection = Some(((index + 1).min(count - 1), false));
                        } else if sensors && i.consume_key(Modifiers::NONE, Key::Home) {
                            selection = Some((0, false));
                        } else if sensors && i.consume_key(Modifiers::NONE, Key::End) {
                            selection = Some((count - 1, false));
                        } else if i.consume_key(Modifiers::SHIFT, Key::F10)
                            || i.consume_key(Modifiers::NONE, Key::Menu)
                        {
                            if let Some(target) = row.target.as_ref() {
                                selection = Some((index, false));
                                dependency = Some(target.clone());
                            }
                        }
                    });
                }
                if response.gained_focus() {
                    if sensors {
                        focused = Some(index);
                    }
                    response.scroll_to_me(None);
                }
            };
            if wide {
                columns(ui, widths, |ui, col| {
                    if col == 0 {
                        field_button(ui, &mut id_action);
                    } else if sensors && (1..=2).contains(&col) {
                        id_cell(ui, row, col, index, &mut self.cell, &mut id_action);
                    } else {
                        ui.add(egui::Label::new(&row.cells[col]).wrap());
                    }
                });
            } else {
                field_button(ui, &mut id_action);
                for (offset, (heading, value)) in
                    headings[1..].iter().zip(&row.cells[1..]).enumerate()
                {
                    if sensors && offset < 2 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(*heading);
                            id_cell(ui, row, offset + 1, index, &mut self.cell, &mut id_action);
                        });
                    } else if !heading.is_empty() {
                        ui.label(format!("{heading}: {value}"));
                    }
                }
            }
            ui.separator();
        }
        if let Some(action) = id_action {
            let cancel = matches!(action, IdAction::Cancel);
            self.edit_ids(action);
            ui.ctx().request_repaint();
            if !cancel {
                return;
            }
        }
        if let Some((index, edit)) = selection {
            if let Some(target) = toggle {
                self.management.toggle(&target, &self.session);
            }
            self.select(index, edit);
            if edit {
                // Row actions precede the table, including on a narrow screen.
                ui.scroll_to_rect(
                    ui.min_rect().with_max_y(ui.min_rect().min.y),
                    Some(egui::Align::TOP),
                );
            }
            if let Some(target) = dependency {
                self.focus_row = false;
                self.tools.open_dependencies(&self.session, &target);
            }
            ui.ctx().request_repaint();
        } else if let Some(index) = focused {
            // Tabbing to a sensor inspects it. Only the checkbox changes group membership.
            self.selected = Some(index);
            self.focused_sensor = self.rows[index].target.clone();
        } else if modal && self.focus_row {
            // Modal focus blocks background widgets for the rest of its closing frame.
            ui.ctx().request_repaint();
        }
    }
}

fn id_cell(
    ui: &mut Ui,
    row: &Row,
    column: usize,
    index: usize,
    cell: &mut Option<CellEdit>,
    action: &mut Option<IdAction>,
) {
    let value = &row.cells[column];
    if !row.editable_ids[column - 1] {
        ui.label(value).on_hover_text("Read only");
        return;
    }
    let Some(Target::Sensor(slot)) = row.target else {
        return;
    };
    let field = View::ManageSensors.columns()[column];
    let id = egui::Id::unique(("sensor_id", slot, column));
    if let Some(edit) = cell
        .as_mut()
        .filter(|e| e.slot == slot && e.column == column)
    {
        let mut output = egui::TextEdit::singleline(&mut edit.value)
            .id(id)
            .desired_width(68.0)
            .show(ui);
        let response = output
            .response
            .response
            .accessible_name(format!("{field} for sensor {slot}"));
        if std::mem::take(&mut edit.focus) {
            response.request_focus();
            response.scroll_to_me(None);
            output
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(edit.value.chars().count()),
                )));
            output.state.store(ui.ctx(), id);
        } else if response.has_focus() || response.lost_focus() {
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                *action = Some(IdAction::Stage);
            } else if response.lost_focus() || ui.input(|i| i.key_pressed(Key::Escape)) {
                action.get_or_insert(IdAction::Cancel);
            }
        }
        if let Some(error) = &edit.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    } else if ui
        .push_id((slot, column), |ui| {
            ui.button(value)
                .accessible_name(format!("Edit {field} for sensor {slot}"))
                .on_hover_text("Edit this sensor only")
                .clicked()
        })
        .inner
    {
        *action = Some(IdAction::Single(index, column));
    }
}

fn columns(ui: &mut Ui, widths: [f32; 4], mut cell: impl FnMut(&mut Ui, usize)) {
    let width = ui.available_width() - 3.0 * ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        for (i, fraction) in widths.into_iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(width * fraction);
                cell(ui, i);
            });
        }
    });
}

fn confirm(frame: &eframe::Frame, title: &str, description: &str) -> bool {
    rfd::MessageDialog::new()
        .set_parent(frame)
        .set_title(title)
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

impl eframe::App for Desktop {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if ui.input(|i| i.viewport().close_requested()) && !self.confirm_discard(frame) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let modal = ui.memory(|m| m.top_modal_layer().is_some());
        let (open, compare, focus_filter) = if modal {
            (false, false, false)
        } else {
            ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::CTRL, Key::O),
                    i.consume_key(Modifiers::CTRL, Key::B),
                    i.consume_key(Modifiers::CTRL, Key::F),
                )
            })
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(12))
            .show(ui, |ui| {
                if self.view == View::ManageSensors && self.session.current.is_some() {
                    let height = ui.available_height();
                    let reserve = if ui.available_width() >= SENSOR_TABLE_WIDTH {
                        135.0
                    } else {
                        185.0
                    };
                    egui::ScrollArea::vertical()
                        .id_salt("management_commands")
                        .max_height((height - reserve).max(60.0).min(height * 0.66))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            self.controls(ui, frame, open, compare, focus_filter)
                        });
                    ui.separator();
                    self.sensor_header(ui, focus_filter);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("management_rows")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.results(ui));
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            self.controls(ui, frame, open, compare, focus_filter);
                            if self.session.current.is_some() {
                                self.results(ui);
                            }
                        });
                }
            });
        if let Some(pair) = self.backup_history.show(ui.ctx(), frame) {
            if self.confirm_discard(frame) {
                let result = self.open_history_pair(pair);
                if let Err(error) = result {
                    self.backup_history.report(error);
                    ui.ctx().request_repaint();
                }
            }
        }
        if let Some(request) = self.fleet_search.show(ui.ctx(), frame) {
            if self.confirm_discard(frame) {
                if let Err(error) = self.open_fleet_model(request) {
                    self.fleet_search.report_open_error(error);
                    ui.ctx().request_repaint();
                }
            }
        }
        self.show_archive_picker(ui.ctx(), frame);
        if let Some(response) = ui
            .memory(|m| m.focused())
            .and_then(|id| ui.ctx().read_response(id))
        {
            ui.ctx().layer_painter(response.layer_id).rect_stroke(
                response.interact_rect,
                2.0,
                egui::Stroke::new(2.0, egui::Color32::from_rgb(0, 80, 160)),
                egui::StrokeKind::Inside,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manage_sensors_keeps_checked_and_focused_slots_across_sort_filter_and_preview() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut app = Desktop::new(&[], true);
        assert_eq!(app.view, View::ManageSensors);
        app.open(&fixtures.join("xact-matrix.bin"), None).unwrap();
        assert_eq!(app.view, View::ManageSensors);
        let first = Target::Sensor(0);
        let last = Target::Sensor(app.rows.len() - 1);
        app.management.toggle(&last, &app.session);
        app.management.toggle(&first, &app.session);
        let checked = vec![first.clone(), last];
        assert_eq!(app.management.checked, checked);

        let end = app.rows.len() - 1;
        app.select(end, false);
        assert_eq!(app.page, 0);
        app.sensor_query.toggle_sort(2);
        app.sensor_query.toggle_sort(2);
        app.refresh();
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Sensor(end))
        );
        app.sensor_query.filters[0] = "sensor not in this model".into();
        app.refresh();
        assert!(app.rows.is_empty());
        assert!(app.selected.is_none());
        assert_eq!(app.management.checked, checked);
        app.sensor_query.clear_filters();
        app.refresh();
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Sensor(end))
        );
        app.session.stage(0, "04", "6800").unwrap();
        app.navigate(View::Staged);
        assert!(app.session.has_edit(&first));
        app.navigate(View::ManageSensors);
        assert_eq!(app.management.checked, checked);
        assert!(app.session.unsaved);

        // Opening another current model clears identities from the previous model.
        app.open(&fixtures.join("layout-references.bin"), None)
            .unwrap();
        assert_eq!(app.view, View::ManageSensors);
        assert!(app.management.checked.is_empty());
    }

    #[test]
    fn comparison_jump_reveals_its_current_slot_without_selecting_it_for_group_edits() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut app = Desktop::new(
            &[
                fixtures.join("throttle-before.bin"),
                fixtures.join("throttle-after.bin"),
            ],
            false,
        );
        app.management.toggle(&Target::Sensor(0), &app.session);
        app.sensor_query.toggle_sort(0);
        app.sensor_query.filters[0] = "no matching sensor".into();
        app.show_current_sensor(3);
        assert_eq!(app.view, View::ManageSensors);
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Sensor(3))
        );
        assert_eq!(app.management.checked, vec![Target::Sensor(0)]);
        assert_eq!(app.sensor_query.sort, Some((0, true)));
        assert!(!app.sensor_query.has_filters() && app.focus_row);
    }

    #[test]
    fn unused_health_findings_select_the_object_name() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        for (fixture, object) in [
            ("curve.bin", "curves[0]"),
            ("variable.bin", "variables[0]"),
            ("widget-timer-source.bin", "timers[0]"),
            ("logic-switch.bin", "logic_switches[0]"),
        ] {
            let mut app = Desktop::new(&[fixtures.join(fixture)], false);
            let report = app.session.health().unwrap();
            assert!(report.unused.iter().any(|path| path == object));
            app.show_finding(object);
            assert_eq!(
                app.rows[app.selected.unwrap()].cells[0],
                format!("{object}.name")
            );
        }
    }

    #[test]
    fn health_jump_selects_a_current_row_despite_filters_and_keeps_staged_ids() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut app = Desktop::new(&[fixtures.join("layout-references.bin")], false);
        app.session.stage(1, "06", "6802").unwrap();
        app.filter = "does not match".into();
        app.refresh();
        let path = "timers[0].name";
        app.show_finding(path);
        assert_eq!(app.rows[app.selected.unwrap()].cells[0], path);
        assert!(app.filter.is_empty() && app.focus_row);
        app.show_finding("timers[999].name");
        assert!(app.message.contains("No decoded row"));
        assert_eq!(app.rows[app.selected.unwrap()].cells[0], path);
        app.show_finding("telemetry.sensors[1].application_id");
        assert_eq!(app.view, View::ManageSensors);
        assert_eq!(app.rows[app.selected.unwrap()].cells[1], "06");
        assert!(app.session.has_edits() && app.management.checked.is_empty());
    }

    #[test]
    fn pasted_rows_can_be_reached_when_the_previous_filter_hides_them() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let current = fixtures.join("throttle-after.bin");
        let backup = fixtures.join("throttle-before.bin");
        let mut app = Desktop::new(&[backup.clone(), current.clone()], true);
        app.session.copy_sensors(&[Target::Sensor(0)]).unwrap();
        let copies = app.session.paste_sensors(None).unwrap();
        app.sensor_query.filters[1] = "no matches".into();
        app.refresh();
        app.management.checked = copies.clone();
        app.refresh_management(true);
        assert!(!app.sensor_query.has_filters());
        assert_eq!(
            app.rows[app.selected.unwrap()].target.as_ref(),
            Some(&copies[0])
        );
        app.navigate(View::Staged);
        assert!(!app.rows.is_empty());
        assert_eq!(app.session.backup.as_ref().unwrap().path, backup);
        assert_eq!(app.session.current.as_ref().unwrap().path, current);
    }

    #[test]
    fn replacing_a_staged_comparison_is_transactional() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let backup = fixtures.join("throttle-before.bin");
        let current = fixtures.join("throttle-after.bin");
        let mut app = Desktop::new(&[backup.clone(), current.clone()], false);
        app.filter = "Throttle amps".into();
        app.refresh();
        app.select(0, true);
        assert_eq!(app.rows[0].cells[1..3], ["6803", "6802"]);
        let Some(Target::Sensor(slot)) = app.rows[0].target else {
            panic!("missing repair target")
        };
        app.session.stage(slot, "03", "6803").unwrap();
        assert!(app
            .open(&fixtures.join("does-not-exist.bin"), None)
            .is_err());
        assert_eq!(app.session.current.as_ref().unwrap().path, current);
        assert_eq!(app.session.backup.as_ref().unwrap().path, backup);
        assert_eq!(app.view, View::Differences(None));
        assert_eq!(app.filter, "Throttle amps");
        assert_eq!(app.selected, Some(0));
        assert!(app.session.unsaved);

        app.open(&current, None).unwrap();
        assert!(app.session.backup.is_none() && !app.session.has_edits());
        assert_eq!(app.view, View::Settings(None));
        assert!(app.filter.is_empty() && app.selected.is_none());
    }

    #[test]
    fn inline_id_cell_stage_and_revert_updates_status_message() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut app = Desktop::new(&[fixtures.join("throttle-after.bin")], true);
        assert_eq!(app.view, View::ManageSensors);

        // 1. Re-commit unchanged Application ID (6802) for slot 0.
        app.edit_ids(IdAction::Single(0, 2));
        assert_eq!(app.cell.as_ref().unwrap().value, "6802");
        app.edit_ids(IdAction::Stage);
        assert!(!app.session.has_edit(&Target::Sensor(0)));
        assert!(!app.session.has_edits());
        assert!(app.cell.is_none());
        assert!(!app.error);
        assert_eq!(
            app.message,
            "Sensor [0] IDs match the opened model. No edit is staged for this sensor."
        );

        // 2. Stage a change to 6803 for slot 0.
        app.edit_ids(IdAction::Single(0, 2));
        app.cell.as_mut().unwrap().value = "6803".into();
        app.edit_ids(IdAction::Stage);
        assert!(app.session.has_edit(&Target::Sensor(0)));
        assert_eq!(
            app.message,
            "Updated sensor [0] only. Review staged changes in Preview edits."
        );

        // 3. Revert slot 0 back to 6802.
        app.edit_ids(IdAction::Single(0, 2));
        app.cell.as_mut().unwrap().value = "6802".into();
        app.edit_ids(IdAction::Stage);
        assert!(!app.session.has_edit(&Target::Sensor(0)));
        assert!(!app.session.has_edits());
        assert_eq!(
            app.message,
            "Sensor [0] IDs match the opened model. No edit is staged for this sensor."
        );

        // 4. With another sensor (slot 1) staged, reverting slot 0 still reports no edit staged for slot 0.
        app.session.stage(1, "03", "6803").unwrap();
        app.edit_ids(IdAction::Single(0, 2));
        app.cell.as_mut().unwrap().value = "6803".into();
        app.edit_ids(IdAction::Stage);
        assert!(app.session.has_edit(&Target::Sensor(0)));
        app.edit_ids(IdAction::Single(0, 2));
        app.cell.as_mut().unwrap().value = "6802".into();
        app.edit_ids(IdAction::Stage);
        assert!(app.session.has_edits());
        assert!(!app.session.has_edit(&Target::Sensor(0)));
        assert_eq!(
            app.message,
            "Sensor [0] IDs match the opened model. No edit is staged for this sensor."
        );

        // 5. Reverting only Application ID when Physical ID is still modified keeps sensor [0] staged.
        app.session.stage(0, "04", "6803").unwrap();
        app.refresh();
        app.edit_ids(IdAction::Single(0, 2));
        app.cell.as_mut().unwrap().value = "6802".into();
        app.edit_ids(IdAction::Stage);
        assert!(app.session.has_edit(&Target::Sensor(0)));
        assert_eq!(
            app.message,
            "Updated sensor [0] only. Review staged changes in Preview edits."
        );
    }

    fn write_stored_zip(path: &Path, member: &str, data: &[u8]) {
        let mut crc = !0u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        crc = !crc;
        let size = u32::try_from(data.len()).unwrap();
        let name = member.as_bytes();
        let name_len = u16::try_from(name.len()).unwrap();
        let mut out = Vec::new();
        // Local file header
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        let cd_offset = u32::try_from(out.len()).unwrap();
        // Central directory header
        out.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name);
        let cd_size = u32::try_from(out.len()).unwrap() - cd_offset;
        // End of central directory
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn selecting_archive_members_preserves_open_model_roles_and_staged_edits() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let current = fixtures.join("throttle-after.bin");
        let backup = fixtures.join("throttle-before.bin");
        let archive =
            std::env::temp_dir().join(format!("ethos-selected-model-{}.zip", std::process::id()));
        let member = "my-archived-model.bin";
        write_stored_zip(&archive, member, &std::fs::read(&backup).unwrap());

        let mut app = Desktop::new(&[], false);
        app.open(&current, None).unwrap();
        let (physical_id, _) = app.session.ids(0).unwrap();
        app.session
            .stage(0, &format!("{physical_id:02X}"), "6803")
            .unwrap();
        app.choose_archive(archive.clone(), true).unwrap();
        assert_eq!(app.archive_picker.take().unwrap().selected, Some(0));
        app.open_archive_selection(&archive, member, true).unwrap();
        assert_eq!(app.view, View::Differences(None));
        assert!(app.session.can_edit());
        assert!(app.session.unsaved);
        assert_eq!(
            app.session
                .backup
                .as_ref()
                .unwrap()
                .archive_member
                .as_deref(),
            Some(member)
        );
        assert!(app
            .open_archive_selection(&archive, "missing.bin", false)
            .is_err());
        assert!(app.session.unsaved);
        assert_eq!(app.session.current.as_ref().unwrap().path, current);
        assert!(app.session.backup.is_some());

        app.open_archive_selection(&archive, member, false).unwrap();
        assert_eq!(app.view, View::Settings(None));
        assert!(app.session.backup.is_none());
        assert!(!app.session.can_edit());
        assert!(!app.session.unsaved);
        app.session.compare_backup(&current, None).unwrap();
        assert_eq!(app.session.current.as_ref().unwrap().path, archive);
        assert_eq!(app.session.backup.as_ref().unwrap().path, current);
        std::fs::remove_file(archive).unwrap();
    }

    #[test]
    fn opening_matched_fleet_models_routes_editable_and_read_only_targets_transactionally() {
        use ethos_model::fleet::{FleetIndex, SportFilter};

        let root = std::env::temp_dir().join(format!("ethos-fleet-desktop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let before = std::fs::read(fixtures.join("throttle-before.bin")).unwrap();
        let layout = std::fs::read(fixtures.join("layout-references.bin")).unwrap();
        let mut x20rs = before.clone();
        x20rs[12..14].copy_from_slice(&0x1581u16.to_le_bytes());

        std::fs::write(root.join("layout-references.bin"), &layout).unwrap();
        std::fs::write(root.join("x20rs-before.bin"), &x20rs).unwrap();
        write_stored_zip(
            &root.join("ETHOS_20260610-2004.zip"),
            "models/archived-before.bin",
            &before,
        );

        let report = FleetIndex::scan(&root)
            .unwrap()
            .find(&SportFilter {
                physical_id: Some(0x03),
                application_id: Some(0x6803),
                ..SportFilter::default()
            })
            .unwrap();

        let find_model = |suffix: &str| {
            report
                .matched
                .iter()
                .find(|entry| entry.model.label_under(&root).ends_with(suffix))
                .unwrap()
                .clone()
        };

        let mut app = Desktop::new(&[], false);
        // Editable loose model opens Manage sensors with its matched slot focused.
        let editable = find_model("layout-references.bin");
        app.open_fleet_model(OpenFleetModel {
            model: editable.model,
            focus_slot: Some(editable.matches[0].slot),
        })
        .unwrap();
        assert!(app.session.can_edit());
        assert_eq!(app.view, View::ManageSensors);
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Sensor(0))
        );

        // Staged edit stays intact if opening a missing/removed fleet target fails.
        app.session.stage(0, "05", "6803").unwrap();
        let mut missing = find_model("x20rs-before.bin");
        missing.model.path = root.join("removed.bin");
        assert!(app
            .open_fleet_model(OpenFleetModel {
                model: missing.model,
                focus_slot: Some(0),
            })
            .is_err());
        assert!(app.session.unsaved);
        assert_eq!(app.view, View::ManageSensors);

        // X20RS model opens Telemetry settings in read-only mode with slot 0 selected.
        let read_only = find_model("x20rs-before.bin");
        app.open_fleet_model(OpenFleetModel {
            model: read_only.model,
            focus_slot: Some(0),
        })
        .unwrap();
        assert!(!app.session.can_edit());
        assert_eq!(app.view, View::Settings(Some("Telemetry".into())));
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Field("telemetry.sensors[0].application_id".into()))
        );

        // Archived ZIP model also opens Telemetry settings in read-only mode.
        let archived = find_model("models/archived-before.bin");
        app.open_fleet_model(OpenFleetModel {
            model: archived.model,
            focus_slot: Some(2),
        })
        .unwrap();
        assert!(!app.session.can_edit());
        assert_eq!(app.view, View::Settings(Some("Telemetry".into())));
        assert_eq!(
            app.rows[app.selected.unwrap()].target,
            Some(Target::Field("telemetry.sensors[2].application_id".into()))
        );

        std::fs::remove_dir_all(&root).unwrap();
    }
}
