use crate::desktop_tools::Tools;
use crate::session::{section_label, Row, Session, Target, View};
use eframe::egui::{self, Key, Modifiers, Ui};
use std::path::{Path, PathBuf};

const PAGE_SIZE: usize = 32;

pub fn run(paths: Vec<PathBuf>) -> Result<(), String> {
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
            Ok(Box::new(Desktop::new(&paths)))
        }),
    )
    .map_err(|e| e.to_string())
}

struct Desktop {
    session: Session,
    tools: Tools,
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
    fn new(paths: &[PathBuf]) -> Self {
        let mut app = Self {
            session: Session::default(),
            tools: Tools::default(),
            view: View::Settings(None),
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
        self.navigate(if earlier.is_some() {
            View::Differences(None)
        } else {
            View::Settings(None)
        });
        Ok(())
    }

    fn navigate(&mut self, view: View) {
        self.view = view;
        self.filter.clear();
        self.inform("");
        self.refresh();
    }

    fn refresh(&mut self) {
        self.rows = self.session.rows(&self.view, &self.filter);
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
                    self.view == View::Telemetry,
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
                .add_enabled(!self.session.unsaved, egui::Button::new("Advanced tools…"))
                .on_hover_text("Open the full sensor editor in a separate window.")
                .on_disabled_hover_text(
                    "Save a copy or undo staged edits before opening the full sensor editor.",
                )
                .clicked()
            {
                let result = crate::open_advanced(&self.session);
                self.report(result);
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
                        let physical = edit_id(ui, "Physical ID (hex)", &mut self.physical, phys);
                        let application = edit_id(ui, "Application ID (hex)", &mut self.application, app);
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
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.session.has_edits(), egui::Button::new("Save copy…"))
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
            });
        }
        self.tools.show(ui, frame, &self.session, target.as_ref());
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
        let mut selection = None;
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
                    columns(ui, |ui, col| {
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
                            ui.add(
                                egui::Button::selectable(
                                    self.selected == Some(index),
                                    &row.cells[0],
                                )
                                .wrap(),
                            )
                        },
                    )
                    .inner
                    .accessible_name(accessible_name());
                if response.clicked() {
                    selection = Some((index, true));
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
                columns(ui, |ui, col| {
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

fn columns(ui: &mut Ui, mut cell: impl FnMut(&mut Ui, usize)) {
    let width = ui.available_width() - 3.0 * ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        for (i, fraction) in [0.43, 0.21, 0.21, 0.15].into_iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(width * fraction);
                cell(ui, i);
            });
        }
    });
}

fn edit_id(ui: &mut Ui, caption: &str, value: &mut String, editable: bool) -> egui::Response {
    let label = ui.label(caption);
    ui.add_enabled(
        editable,
        egui::TextEdit::singleline(value).desired_width(65.0),
    )
    .labelled_by(label.id)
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
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).inner_margin(12)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.file_row(ui, frame, false, open);
                self.file_row(ui, frame, true, compare);
                self.navigation(ui);
                ui.separator();
                if self.session.current.is_some() {
                    ui.heading(self.view.title());
                    self.filters(ui, focus_filter);
                    self.actions(ui, frame);
                } else {
                    ui.label("Open the current model, then choose its earlier backup to see what changed.");
                }
                if !self.message.is_empty() {
                    if self.error { ui.colored_label(ui.visuals().error_fg_color, &self.message); }
                    else { ui.label(&self.message); }
                }
                if self.session.current.is_some() {
                    let warnings = self.session.warnings();
                    if !warnings.is_empty() {
                        ui.collapsing(format!("Model warnings ({})", warnings.len()), |ui| {
                            for warning in warnings { ui.label(warning); }
                        });
                    }
                    self.results(ui);
                }
            });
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
    fn replacing_a_staged_comparison_is_transactional() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let backup = fixtures.join("throttle-before.bin");
        let current = fixtures.join("throttle-after.bin");
        let mut app = Desktop::new(&[backup.clone(), current.clone()]);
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
