use crate::desktop_tools::Tools;
use crate::sensor_management::{labeled_input, SensorManagement, Update};
use crate::session::{section_label, Row, Session, Target, View};
use eframe::egui::{self, Key, Modifiers, Ui};
use std::path::{Path, PathBuf};

const PAGE_SIZE: usize = 32;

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

struct Desktop {
    session: Session,
    tools: Tools,
    management: SensorManagement,
    managing: bool,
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
            session: Session::default(),
            tools: Tools::default(),
            management: SensorManagement::default(),
            managing: advanced,
            preview_warnings: Ok(Vec::new()),
            discard_review: false,
            view: if advanced {
                View::Telemetry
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
        self.tools = Tools::default();
        self.management = SensorManagement::default();
        if self.managing {
            self.manage();
        } else if earlier.is_some() {
            self.navigate(View::Differences(None));
        } else {
            self.navigate(View::Settings(None));
        }
        Ok(())
    }

    fn navigate(&mut self, view: View) {
        self.managing = false;
        self.view = view;
        self.filter.clear();
        self.inform("");
        self.refresh();
    }

    fn manage(&mut self) {
        self.navigate(View::Telemetry);
        self.managing = true;
        self.management.sync_ids(&self.session);
    }

    fn refresh(&mut self) {
        self.rows = self.session.rows(&self.view, &self.filter);
        if self.view == View::Staged && self.session.has_edits() {
            self.preview_warnings = self.session.export_warnings();
        } else {
            self.preview_warnings = Ok(Vec::new());
        }
        self.page = 0;
        self.selected = None;
        self.focus_editor = false;
        self.focus_row = false;
    }

    fn select(&mut self, index: usize, edit: bool) {
        self.selected = Some(index);
        self.page = index / PAGE_SIZE;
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
        let enabled = !earlier || self.session.current.is_some();
        let clicked = ui
            .horizontal_wrapped(|ui| {
                let button = ui.add_enabled(enabled, egui::Button::new(label));
                if let Some(opened) = opened {
                    ui.label(
                        opened
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    )
                    .on_hover_text(opened.path.display().to_string());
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
            .add_filter("ETHOS model", &["bin"]);
        if let Some(folder) = opened
            .or(self.session.current.as_ref())
            .and_then(|m| m.path.parent())
        {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            let result = if earlier {
                self.session
                    .compare_backup(&path)
                    .map(|()| self.navigate(View::Differences(None)))
            } else if self.confirm_discard(frame) {
                self.open(&path, None)
            } else {
                return;
            };
            self.report(result);
        }
    }

    fn navigation(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let has_current = self.session.current.is_some();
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
                    View::Telemetry,
                    "Telemetry IDs",
                    self.view == View::Telemetry && !self.managing,
                    has_current,
                ),
                (
                    View::Staged,
                    "Preview edits",
                    self.view == View::Staged,
                    has_current,
                ),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::selectable(is_active, label))
                    .clicked()
                {
                    self.navigate(view);
                }
            }
            if ui
                .add_enabled(
                    has_current,
                    egui::Button::selectable(self.managing, "Manage sensors"),
                )
                .clicked()
            {
                self.manage();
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
        if self.managing {
            let start = (self.page * PAGE_SIZE).min(self.rows.len());
            let end = (start + PAGE_SIZE).min(self.rows.len());
            if let Some(update) =
                self.management
                    .show(ui, &mut self.session, &self.rows, &self.rows[start..end])
            {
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
            let focused = self
                .selected
                .and_then(|i| self.rows.get(i))
                .and_then(|r| r.target.as_ref());
            self.tools.show(ui, frame, &self.session, focused);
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
                    if ui.button("Show in Telemetry IDs").clicked() {
                        self.navigate(View::Telemetry);
                        if let Some(index) = self
                            .rows
                            .iter()
                            .position(|r| r.target == Some(Target::Sensor(slot)))
                        {
                            self.select(index, false);
                        }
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
                                if self.view == View::Telemetry {
                                    self.rows = self.session.rows(&self.view, &self.filter);
                                    self.selected = self.rows.iter().position(|r| r.target.as_ref() == target.as_ref());
                                    self.page = self.selected.unwrap_or(0) / PAGE_SIZE;
                                }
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
                        ui.label(Session::field_help(field));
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
        self.tools.show(ui, frame, &self.session, target.as_ref());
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
            self.filter.clear();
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
        self.navigation(ui);
        ui.separator();
        if self.session.current.is_some() {
            ui.heading(if self.managing {
                "Manage sensors"
            } else {
                self.view.title()
            });
            self.filters(ui, focus_filter);
            self.actions(ui, frame);
        } else {
            ui.label(if self.managing {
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
        if count == 0 {
            ui.label(if !self.filter.is_empty() { "No rows match this filter." } else { match self.view {
                View::Differences(_) => "No decoded differences.",
                View::Staged => "No staged edits. Select a telemetry sensor or a changed telemetry ID to stage a repair.",
                _ => "No rows in this view.",
            }});
            return;
        }
        let start = self.page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(count);
        let mut new_page = self.page;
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
        let wide = ui.available_width() >= 740.0;
        let widths = if self.view == View::Telemetry {
            [0.36, 0.15, 0.18, 0.31]
        } else {
            [0.43, 0.21, 0.21, 0.15]
        };
        let mut selection = None;
        let mut toggle = None;
        let mut dependency = None;
        self.focus_row |= self.tools.take_row_focus();
        let modal = ui.memory(|m| m.top_modal_layer().is_some());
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
                if wide {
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
            let mut field_button = |ui: &mut Ui| {
                let response = ui
                    .scope_builder(
                        egui::UiBuilder::new()
                            .scope_id(egui::Id::unique(("inspector_result", index))),
                        |ui| {
                            if self.managing {
                                let mut checked = row
                                    .target
                                    .as_ref()
                                    .is_some_and(|t| self.management.checked.contains(t));
                                ui.checkbox(&mut checked, &row.cells[0])
                            } else {
                                ui.add(
                                    egui::Button::selectable(
                                        self.selected == Some(index),
                                        &row.cells[0],
                                    )
                                    .wrap(),
                                )
                            }
                        },
                    )
                    .inner
                    .accessible_name(accessible_name());
                if response.clicked() {
                    if self.managing {
                        toggle = row.target.clone();
                    }
                    selection = Some((index, !self.managing));
                }
                if restore_focus && self.selected == Some(index) {
                    response.request_focus();
                    response.scroll_to_me(None);
                }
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
                    response.scroll_to_me(None);
                }
            };
            if wide {
                columns(ui, widths, |ui, col| {
                    if col == 0 {
                        field_button(ui);
                    } else {
                        ui.add(egui::Label::new(&row.cells[col]).wrap());
                    }
                });
            } else {
                field_button(ui);
                for (heading, value) in headings[1..].iter().zip(&row.cells[1..]) {
                    if !heading.is_empty() {
                        ui.label(format!("{heading}: {value}"));
                    }
                }
            }
            ui.separator();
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
        } else if modal && self.focus_row {
            // Modal focus blocks background widgets for the rest of its closing frame.
            ui.ctx().request_repaint();
        }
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
                if self.managing && self.session.current.is_some() {
                    let height = ui.available_height();
                    egui::ScrollArea::vertical()
                        .id_salt("management_commands")
                        .max_height(height * 0.72)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            self.controls(ui, frame, open, compare, focus_filter)
                        });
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
    fn manage_sensors_keeps_checked_slots_across_filters_pages_and_preview() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut app = Desktop::new(&[], true);
        assert!(app.managing);
        app.open(&fixtures.join("xact-matrix.bin"), None).unwrap();
        assert!(app.managing);
        let first = Target::Sensor(0);
        let last = Target::Sensor(app.rows.len() - 1);
        app.management.toggle(&last, &app.session);
        app.management.toggle(&first, &app.session);
        let checked = vec![first.clone(), last];
        assert_eq!(app.management.checked, checked);

        app.page = 2;
        app.filter = "sensor not in this model".into();
        app.refresh();
        assert!(app.rows.is_empty());
        assert_eq!(app.management.checked, checked);
        app.session.stage(0, "04", "6800").unwrap();
        app.navigate(View::Staged);
        assert!(!app.managing && app.session.has_edit(&first));
        app.manage();
        assert_eq!(app.management.checked, checked);
        assert!(app.session.unsaved);

        // Opening another current model clears identities from the previous model.
        app.open(&fixtures.join("layout-references.bin"), None)
            .unwrap();
        assert!(app.managing && app.management.checked.is_empty());
    }

    #[test]
    fn pasted_rows_can_be_reached_when_the_previous_filter_hides_them() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let current = fixtures.join("throttle-after.bin");
        let backup = fixtures.join("throttle-before.bin");
        let mut app = Desktop::new(&[backup.clone(), current.clone()], true);
        app.session.copy_sensors(&[Target::Sensor(0)]).unwrap();
        let copies = app.session.paste_sensors(None).unwrap();
        app.filter = "no matches".into();
        app.refresh();
        app.management.checked = copies.clone();
        app.refresh_management(true);
        assert!(app.filter.is_empty());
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
}
