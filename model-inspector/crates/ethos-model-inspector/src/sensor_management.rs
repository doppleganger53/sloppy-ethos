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

struct ActiveGroup {
    targets: Vec<Target>,
    physical: String,
    application: String,
    permissions: IdPermissions,
    focus: bool,
}

impl ActiveGroup {
    fn new(session: &Session, targets: Vec<Target>) -> Option<Self> {
        let (p, a) = session.group_ids(&targets).ok()?;
        let slots = targets.iter().filter_map(Target::sensor_slot);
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
        Some(Self {
            targets,
            physical: format!("{p:02X}"),
            application: format!("{a:04X}"),
            permissions: IdPermissions {
                physical,
                application,
            },
            focus: true,
        })
    }
}

#[derive(Default)]
pub struct SensorManagement {
    pub checked: Vec<Target>,
    group: Option<ActiveGroup>,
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
        self.sync_checked(session);
    }

    fn add_filtered(&mut self, rows: &[Row], session: &Session) {
        for target in rows.iter().filter_map(|row| row.target.as_ref()) {
            if !self.checked.contains(target) {
                self.checked.push(target.clone());
            }
        }
        self.sync_checked(session);
    }

    pub fn sync_checked(&mut self, session: &Session) {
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
    }

    pub fn group_active(&self) -> bool {
        self.group.is_some()
    }

    pub fn editing(&self, target: &Target) -> bool {
        self.group
            .as_ref()
            .is_some_and(|group| group.targets.contains(target))
    }

    pub fn end_group(&mut self) {
        self.group = None;
    }

    /// Freeze the group by slot using the values currently displayed, including
    /// pending edits. Neither filters nor a later ID collision can expand it.
    pub fn start_group(&mut self, session: &Session, slot: usize) {
        self.end_group();
        let Some(ids) = session.ids(slot) else { return };
        let Some(current) = &session.current else {
            return;
        };
        let targets = current
            .model
            .sensors()
            .iter()
            .filter(|sensor| session.ids(sensor.slot) == Some(ids))
            .map(|sensor| Target::Sensor(sensor.slot))
            .collect();
        self.group = ActiveGroup::new(session, targets);
    }

    fn open_dialog(&mut self, dialog: Dialog, opener: egui::Id) {
        self.end_group();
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
        rows: &[Row],
    ) -> Option<Result<Update, String>> {
        let group = self.group.as_mut()?;
        let physical_editable = group.permissions.physical;
        let range = group.permissions.application.clone();
        let total = group.targets.len();
        let visible = rows
            .iter()
            .filter(|row| {
                row.target
                    .as_ref()
                    .is_some_and(|t| group.targets.contains(t))
            })
            .count();
        let mut summary = format!(
            "Editing group · {total} matching sensor{}",
            if total == 1 { "" } else { "s" }
        );
        if visible < total {
            summary.push_str(&format!(" · {} hidden by filter", total - visible));
        }
        ui.strong(summary);
        if let Some(range) = &range {
            ui.label(format!(
                "Physical ID 00–1B · Application ID {:04X}–{:04X}",
                range.start(),
                range.end()
            ));
        } else {
            ui.label("Physical ID 00–1B · Application ID is read only for this group.");
        }
        let can_undo = group.targets.iter().any(|target| session.has_edit(target));
        let (stage, undo, cancel) = ui
            .horizontal_wrapped(|ui| {
                let p = labeled_input(
                    ui,
                    "Physical ID (hex)",
                    &mut group.physical,
                    physical_editable,
                    57.0,
                );
                let a = labeled_input(
                    ui,
                    "Application ID (hex)",
                    &mut group.application,
                    range.is_some(),
                    68.0,
                );
                if std::mem::take(&mut group.focus) {
                    let focus = if range.is_some() { &a } else { &p };
                    focus.request_focus();
                    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), focus.id) {
                        let value = if range.is_some() {
                            &group.application
                        } else {
                            &group.physical
                        };
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(value.len()),
                            )));
                        state.store(ui.ctx(), focus.id);
                    }
                    focus.scroll_to_me(None);
                }
                let in_field = p.has_focus() || a.has_focus() || p.lost_focus() || a.lost_focus();
                let stage = ui
                    .add_enabled(
                        physical_editable || range.is_some(),
                        egui::Button::new("Stage group edit"),
                    )
                    .clicked()
                    || (in_field && ui.input(|i| i.key_pressed(Key::Enter)));
                let undo = ui
                    .add_enabled(can_undo, egui::Button::new("Undo group IDs"))
                    .clicked();
                let cancel = ui.button("Close group editor").clicked()
                    || (in_field && ui.input(|i| i.key_pressed(Key::Escape)));
                (stage, undo, cancel)
            })
            .inner;
        if cancel {
            self.end_group();
            return Some(Ok(Update::RestoreRow));
        }
        if undo {
            for target in &group.targets {
                session.remove(target);
            }
            self.end_group();
            return Some(Ok(Update::Changed {
                message: "Pending group ID changes removed.".into(),
                reveal: false,
            }));
        }
        if stage {
            return Some(
                session
                    .stage_group(&group.targets, &group.physical, &group.application)
                    .map(|()| {
                        let message = if group.targets.iter().any(|target| session.has_edit(target))
                        {
                            format!("ID changes staged for {total} matching sensors.")
                        } else {
                            "The group IDs match the opened model.".into()
                        };
                        Update::Changed {
                            message,
                            reveal: false,
                        }
                    }),
            );
        }
        None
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
        let mut summary = format!("{} checked for copy/delete", self.checked.len());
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
                self.sync_checked(session);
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
                _ => session.group_ids(&self.checked).is_ok(),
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
                self.end_group();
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
                        self.sync_checked(session);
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
        if let Some(change) = self.group_editor(ui, session, rows) {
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
                self.sync_checked(session);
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
            self.sync_checked(session);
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
    fn name_edit_freezes_the_matching_pair_independently_of_checks_and_clipboard() {
        let mut session = Session::default();
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/xact-matrix.bin");
        session.open(&file, None).unwrap();
        let mut manager = SensorManagement::default();
        manager.toggle(&Target::Sensor(6), &session);
        session.copy_sensors(&manager.checked).unwrap();
        // Same application, different physical ID: exclude slot 5.
        session.stage(5, "07", "6800").unwrap();
        manager.start_group(&session, 0);
        assert!(manager.group_active());
        let editing = manager.group.as_ref().unwrap().targets.clone();
        assert_eq!(editing, (0..5).map(Target::Sensor).collect::<Vec<_>>());
        assert!(session.stage_group(&editing, "04", "6810").is_err());
        assert_eq!(session.ids(0), Some((3, 0x6800)));
        // Temporarily collide with slot 6, then continue editing the original five.
        session.stage_group(&editing, "03", "6801").unwrap();
        session.stage_group(&editing, "04", "6801").unwrap();
        assert!((0..5).all(|slot| session.ids(slot) == Some((4, 0x6801))));
        assert_eq!(session.ids(5), Some((7, 0x6800)));
        assert_eq!(session.ids(6), Some((3, 0x6801)));
        assert_eq!(manager.checked, vec![Target::Sensor(6)]);
        assert_eq!(
            session.paste_sensors(None).unwrap(),
            vec![Target::Sensor(96)]
        );
        assert_eq!(session.ids(96), session.ids(6));
    }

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

    #[test]
    fn active_group_requires_valid_matching_targets() {
        let mut session = Session::default();
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/xact-matrix.bin");
        session.open(&file, None).unwrap();

        assert!(ActiveGroup::new(&session, vec![]).is_none());
        assert!(ActiveGroup::new(&session, vec![Target::Sensor(0), Target::Sensor(6)]).is_none());
        assert!(ActiveGroup::new(&session, vec![Target::Sensor(0), Target::Draft(0)]).is_none());

        let mut manager = SensorManagement::default();
        manager.start_group(&session, 0);
        assert!(manager.group_active());
        assert!(manager.group.is_some());

        manager.start_group(&session, 999);
        assert!(!manager.group_active());
        assert!(manager.group.is_none());

        manager.start_group(&session, 0);
        assert!(manager.group_active());
        manager.start_group(&Session::default(), 0);
        assert!(!manager.group_active());
        assert!(manager.group.is_none());
    }
}
