use crate::delete_review::DeleteReview;
use crate::session::{Row, Session, Target};
use eframe::egui::{self, Key, Ui};
use ethos_model::{SensorDraft, SENSOR_FIELDS};
use std::ops::RangeInclusive;

/// Changes that also affect the sensor table or status line.
pub enum Update {
    Notice(String),
    Changed { message: String, reveal: bool },
    RestoreRow,
}

enum Dialog {
    Draft {
        id: Option<usize>,
        fields: SensorDraft,
    },
    Paste {
        count: usize,
        physical: String,
        application: String,
    },
    Delete(DeleteReview),
}

struct IdPermissions {
    physical: bool,
    application: Option<RangeInclusive<u16>>,
}

#[derive(Default)]
pub struct SensorManagement {
    pub checked: Vec<Target>,
    physical: String,
    application: String,
    permissions: Option<IdPermissions>,
    dialog: Option<Dialog>,
    error: String,
    first_frame: bool,
    opener: Option<egui::Id>,
    restore_opener: Option<egui::Id>,
}

impl SensorManagement {
    pub fn toggle(&mut self, target: &Target, session: &Session) {
        if let Some(i) = self.checked.iter().position(|t| t == target) {
            self.checked.remove(i);
        } else {
            self.checked.push(target.clone());
        }
        self.sync_ids(session);
    }

    fn add_filtered(&mut self, rows: &[Row], session: &Session) {
        for target in rows.iter().filter_map(|row| row.target.as_ref()) {
            if !self.checked.contains(target) {
                self.checked.push(target.clone());
            }
        }
        self.sync_ids(session);
    }

    pub fn sync_ids(&mut self, session: &Session) {
        // Match the radio's slot order even if rows were checked in another order.
        self.checked.sort_by_key(Target::slot_order);
        let sensor_count = session
            .current
            .as_ref()
            .map_or(0, |m| m.model.telemetry_paths().len());
        self.checked.retain(|t| match t {
            Target::Sensor(slot) => *slot < sensor_count,
            Target::Draft(id) => session.draft(*id).is_some(),
            Target::Field(_) => false,
        });
        self.permissions = session.group_ids(&self.checked).ok().map(|(p, a)| {
            self.physical = format!("{p:02X}");
            self.application = format!("{a:04X}");
            let slots = self.checked.iter().filter_map(Target::sensor_slot);
            let physical = slots.clone().all(|slot| session.id_permissions(slot).0);
            let application = slots
                .clone()
                .next()
                .and_then(|slot| session.application_range(slot))
                .filter(|range| {
                    slots
                        .clone()
                        .all(|slot| session.application_range(slot).as_ref() == Some(range))
                });
            IdPermissions {
                physical,
                application,
            }
        });
    }

    fn open_dialog(&mut self, dialog: Dialog, opener: egui::Id) {
        self.dialog = Some(dialog);
        self.opener = Some(opener);
        self.error.clear();
        self.first_frame = true;
    }

    fn close_dialog(&mut self) {
        self.dialog = None;
        self.restore_opener = self.opener.take();
        self.error.clear();
    }

    fn group_editor(
        &mut self,
        ui: &mut Ui,
        session: &mut Session,
    ) -> Option<Result<Update, String>> {
        if self.checked.is_empty() {
            return None;
        }
        let matching = self.permissions.is_some();
        let physical_editable = self.permissions.as_ref().is_some_and(|p| p.physical);
        let range = self
            .permissions
            .as_ref()
            .and_then(|p| p.application.clone());
        let can_edit = physical_editable || range.is_some();
        if !matching && self.checked.len() > 1 {
            ui.label("Group ID edits and group copies require S.Port sensors with matching Physical and Application IDs.");
        }
        let can_undo = self
            .checked
            .iter()
            .any(|t| matches!(t, Target::Sensor(_)) && session.has_edit(t));
        let mut update = None;
        ui.horizontal_wrapped(|ui| {
            if matching {
                labeled_input(ui, "Physical ID (hex)", &mut self.physical, physical_editable, 57.0);
                labeled_input(ui, "Application ID (hex)", &mut self.application, range.is_some(), 68.0);
            }
            if ui.add_enabled(can_edit, egui::Button::new("Stage IDs")).clicked() {
                update = Some(session.stage_group(&self.checked, &self.physical, &self.application).map(|()| {
                    self.sync_ids(session);
                    let message = if self.checked.iter().any(|target| session.has_edit(target)) {
                        format!("ID changes staged for {} selected sensors.", self.checked.len())
                    } else {
                        "The selected IDs match the model. No ID changes are staged for these sensors.".into()
                    };
                    Update::Changed { message, reveal: false }
                }));
            }
            if ui.add_enabled(can_undo, egui::Button::new("Undo selected IDs")).clicked() {
                for target in &self.checked {
                    if matches!(target, Target::Sensor(_)) { session.remove(target); }
                }
                self.sync_ids(session);
                update = Some(Ok(Update::Changed { message: "Removed staged ID changes from the selected sensors.".into(), reveal: false }));
            }
        });
        if matching {
            if let Some(range) = range {
                ui.label(format!(
                    "Physical ID 00–1B · Application ID {:04X}–{:04X}",
                    range.start(),
                    range.end()
                ));
            } else {
                ui.label("Physical ID 00–1B · Application ID is read only for this selection.");
            }
        }
        update
    }

    /// Controls operate on checked identities, including rows hidden by filters.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        session: &mut Session,
        rows: &[Row],
    ) -> Option<Result<Update, String>> {
        let visible = |r: &&Row| r.target.as_ref().is_some_and(|t| self.checked.contains(t));
        let filtered = rows.iter().filter(visible).count();
        let hidden = self.checked.len() - filtered;
        let mut summary = format!("{} selected", self.checked.len());
        if hidden != 0 {
            summary += &format!(" · {hidden} hidden by filter");
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(summary);
            if ui
                .add_enabled(
                    !rows.is_empty() && filtered < rows.len(),
                    egui::Button::new("Select filtered"),
                )
                .clicked()
            {
                self.add_filtered(rows, session);
            }
            if ui
                .add_enabled(
                    !self.checked.is_empty(),
                    egui::Button::new("Clear selection"),
                )
                .clicked()
            {
                self.checked.clear();
                self.sync_ids(session);
            }
        });

        let mut update = None;
        ui.horizontal_wrapped(|ui| {
            let add = ui.button("Add sensor…");
            let draft = match &self.checked[..] {
                [Target::Draft(id)] => Some(*id),
                _ => None,
            };
            let edit = ui.add_enabled(draft.is_some(), egui::Button::new("Edit draft…"));
            let can_copy = match &self.checked[..] {
                [] | [Target::Draft(_)] => false,
                [Target::Sensor(_)] => true,
                _ => self.permissions.is_some(),
            };
            let copy = ui.add_enabled(can_copy, egui::Button::new("Copy selected"));
            let paste = ui.add_enabled(session.can_paste(), egui::Button::new("Paste sensors"));
            let delete = ui.add_enabled(
                !self.checked.is_empty(),
                egui::Button::new("Delete selected…"),
            );
            if let Some(id) = self.restore_opener.take() {
                for response in [&add, &edit, &paste, &delete] {
                    if response.id == id && response.enabled() {
                        response.request_focus();
                    }
                }
            }
            if add.clicked() {
                self.open_dialog(
                    Dialog::Draft {
                        id: None,
                        fields: SensorDraft::default(),
                    },
                    add.id,
                );
            }
            if edit.clicked() {
                if let Some((id, fields)) =
                    draft.and_then(|id| Some((id, session.draft(id)?.clone())))
                {
                    self.open_dialog(
                        Dialog::Draft {
                            id: Some(id),
                            fields,
                        },
                        edit.id,
                    );
                }
            }
            if copy.clicked() {
                update = Some(session.copy_sensors(&self.checked).map(|()| {
                    Update::Notice(format!("Copied {} sensor rows.", self.checked.len()))
                }));
            }
            if paste.clicked() {
                if let Some((count, p, a)) = session.copied_group() {
                    self.open_dialog(
                        Dialog::Paste {
                            count,
                            physical: format!("{p:02X}"),
                            application: format!("{a:04X}"),
                        },
                        paste.id,
                    );
                } else {
                    update = Some(session.paste_sensors(None).map(|targets| {
                        self.checked = targets;
                        self.sync_ids(session);
                        Update::Changed {
                            message: "Pasted one sensor. Review its IDs before saving.".into(),
                            reveal: true,
                        }
                    }));
                }
            }
            if delete.clicked() {
                self.open_dialog(
                    Dialog::Delete(DeleteReview::new(session, self.checked.clone())),
                    delete.id,
                );
            }
        });
        if let Some(change) = self.group_editor(ui, session) {
            update = Some(change);
        }
        if let Some(change) = self.show_dialog(ui, session) {
            update = Some(Ok(change));
        }
        update
    }

    fn show_dialog(&mut self, ui: &mut Ui, session: &mut Session) -> Option<Update> {
        let dialog = self.dialog.as_mut()?;
        if let Dialog::Delete(review) = dialog {
            let staged = review.show(ui, session)?;
            self.close_dialog();
            if staged {
                self.restore_opener = None;
                self.checked.clear();
                self.sync_ids(session);
                return Some(Update::Changed {
                    message: "Deletion staged. Review the affected objects in Preview edits."
                        .into(),
                    reveal: false,
                });
            }
            return Some(Update::RestoreRow);
        }
        let first = std::mem::take(&mut self.first_frame);
        let width = (ui.ctx().content_rect().width() - 48.0).clamp(80.0, 470.0);
        let height = (ui.ctx().content_rect().height() - 140.0).max(96.0);
        let mut staged = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("sensor_management_form")).show(ui.ctx(), |ui| {
            ui.set_width(width);
            let command = match dialog {
                Dialog::Draft { id, fields } => {
                    ui.heading(if id.is_some() { "Edit sensor draft" } else { "New S.Port sensor" });
                    egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                        for (index,label) in SENSOR_FIELDS.iter().enumerate() {
                            let response = ui.horizontal_wrapped(|ui| labeled_input(ui, label, &mut fields.values[index], true, if index == 0 { 195.0 } else { 70.0 })).inner;
                            if index == 0 && first { response.request_focus(); }
                        }
                        ui.label("Module and Band: 0–1 · Routing: 0 · Sub-ID: 0–255. Physical and Application IDs use hexadecimal.");
                        let missing = fields.missing();
                        if !missing.is_empty() { ui.label(format!("Incomplete draft — missing: {}", missing.join(", "))); }
                    });
                    "Stage sensor"
                }
                Dialog::Paste { count, physical, application } => {
                    ui.heading("Paste sensor group");
                    ui.label(format!("Apply these IDs to {count} copies. Each sensor keeps its original sub-ID."));
                    let response = ui.horizontal_wrapped(|ui| labeled_input(ui,"Physical ID (hex)",physical,true,64.0)).inner;
                    if first { response.request_focus(); }
                    ui.horizontal_wrapped(|ui| labeled_input(ui,"Application ID (hex)",application,true,72.0));
                    "Paste group"
                }
                Dialog::Delete(_) => unreachable!(),
            };
            if !self.error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &self.error); }
            ui.horizontal_wrapped(|ui| {
                if ui.button(command).clicked() {
                    let result = match dialog {
                        Dialog::Draft { id, fields } => {
                            let result = match id {
                                Some(id) => session.update_draft(*id, fields.clone()),
                                None => session.create_draft(fields.clone()),
                            };
                            result.map(|target| {
                                let msg = if matches!(target, Target::Draft(_)) { "Incomplete sensor draft staged. Complete its fields before saving." } else { "New S.Port sensor staged." };
                                (vec![target], msg)
                            })
                        }
                        Dialog::Paste { physical, application, .. } => session.paste_sensors(Some((physical, application))).map(|targets| (targets, "Sensor group pasted.")),
                        Dialog::Delete(_) => unreachable!(),
                    };
                    match result {
                        Ok(value) => staged = Some(value),
                        Err(error) => self.error = error,
                    }
                }
                cancel = ui.button("Cancel").clicked();
            });
        });
        if let Some((targets, msg)) = staged {
            self.close_dialog();
            self.restore_opener = None;
            self.checked = targets;
            self.sync_ids(session);
            return Some(Update::Changed {
                message: msg.into(),
                reveal: true,
            });
        }
        if cancel
            || (modal.is_top_modal
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)))
        {
            self.close_dialog();
            ui.ctx().request_repaint();
        }
        None
    }
}

pub(crate) fn labeled_input(
    ui: &mut Ui,
    caption: &str,
    value: &mut String,
    enabled: bool,
    width: f32,
) -> egui::Response {
    let label = ui.label(caption);
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(value).desired_width(width),
    )
    .labelled_by(label.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensor_table::SensorQuery;
    use crate::session::View;
    use std::path::Path;

    #[test]
    fn select_filtered_operates_on_every_matching_identity_across_sort_changes() {
        let mut session = Session::default();
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/xact-matrix.bin");
        session.open(&file, None).unwrap();
        let mut manager = SensorManagement::default();
        let mut query = SensorQuery::default();
        let mut rows = session.rows(&View::ManageSensors, "");
        query.toggle_sort(3);
        query.apply(&mut rows);
        manager.add_filtered(&rows, &session);
        assert_eq!(
            manager.checked,
            (0..96).map(Target::Sensor).collect::<Vec<_>>()
        );

        manager.checked.clear();
        query.filters[2] = "6800".into();
        query.apply(&mut rows);
        manager.add_filtered(&rows, &session);
        assert_eq!(
            manager.checked,
            (0..6).map(Target::Sensor).collect::<Vec<_>>()
        );
        query.filters[2] = "680F".into();
        query.toggle_sort(0);
        let mut rows = session.rows(&View::ManageSensors, "");
        query.apply(&mut rows);
        assert!(rows
            .iter()
            .all(|row| !manager.checked.contains(row.target.as_ref().unwrap())));
        session.stage_group(&manager.checked, "04", "6804").unwrap();
        assert_eq!(session.ids(5), Some((4, 0x6804)));
        assert_eq!(session.ids(95), Some((3, 0x680F)));
    }
}
