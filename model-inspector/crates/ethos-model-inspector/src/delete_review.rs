use crate::session::{DeletionEffects, Session, Target};
use eframe::egui::{self, Ui};

pub struct DeleteReview {
    selection: Vec<Target>,
    cascade: bool,
    allow_warnings: bool,
    effects: Result<DeletionEffects, String>,
    error: Option<String>,
    focus_cancel: bool,
}

impl DeleteReview {
    pub fn new(session: &Session, selection: Vec<Target>) -> Self {
        let effects = session.deletion_preview(&selection, false);
        Self {
            selection,
            cascade: false,
            allow_warnings: false,
            effects,
            error: None,
            focus_cancel: true,
        }
    }

    fn can_stage(&self) -> bool {
        self.effects.as_ref().is_ok_and(|effects| {
            effects.count() > 0 && (effects.blockers.is_empty() || self.allow_warnings)
        })
    }

    fn refresh(&mut self, session: &Session) {
        self.allow_warnings = false;
        self.error = None;
        self.effects = session.deletion_preview(&self.selection, self.cascade);
    }

    fn stage(&mut self, session: &mut Session) -> bool {
        if !self.can_stage() {
            return false;
        }
        let current = session.deletion_preview(&self.selection, self.cascade);
        if current != self.effects {
            self.effects = current;
            self.allow_warnings = false;
            self.error = Some("The affected objects changed. Review the updated list.".into());
            return false;
        }
        match session.delete_sensors(&self.selection, self.cascade, self.allow_warnings) {
            Ok(()) => true,
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// Returns Some(true) after staging, Some(false) on cancel, or None while open.
    pub fn show(&mut self, ui: &mut Ui, session: &mut Session) -> Option<bool> {
        let ctx = ui.ctx().clone();
        let modal = egui::Modal::new(egui::Id::unique("delete_sensor_review")).show(&ctx, |ui| {
            let bounds = ctx.content_rect();
            ui.set_width((bounds.width() - 48.0).clamp(80.0, 570.0));
            ui.heading("Review sensor deletion");
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height((bounds.height() - 150.0).max(60.0))
                .show(ui, |ui| {
                    if self.selection.iter().any(|t| matches!(t, Target::Sensor(_))) {
                        if ui.checkbox(&mut self.cascade, "Cascade delete").changed() {
                            self.refresh(session);
                        }
                        ui.label("Cascade includes objects that rely on the selected sensors.");
                    }
                    match &self.effects {
                        Ok(effects) => {
                            show_group(ui, "Selected sensors", &effects.selected);
                            show_group(ui, "Selected drafts", &effects.drafts);
                            show_group(ui, "Direct dependents to remove", &effects.direct);
                            show_group(ui, "Indirect dependents to remove", &effects.indirect);
                            if effects.clears_widgets {
                                ui.label("Removed widgets leave empty slots in the screen layout.");
                            }
                            if !effects.blockers.is_empty() {
                                show_group(ui, "Dependency warnings", &effects.blockers);
                                ui.label("Staging clears known references to deleted objects in retained settings. Unknown references may break.");
                                ui.checkbox(&mut self.allow_warnings, "Allow dependency warnings");
                            }
                        }
                        Err(error) => { ui.colored_label(ui.visuals().error_fg_color, error); }
                    }
                    if let Some(error) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let cancel = ui.button("Cancel");
                if std::mem::take(&mut self.focus_cancel) {
                    cancel.request_focus();
                }
                let stage = ui.add_enabled(self.can_stage(), egui::Button::new("Stage deletion"));
                (cancel.clicked(), stage.clicked())
            }).inner
        });
        let (cancel, stage) = modal.inner;
        if cancel || modal.should_close() {
            Some(false)
        } else if stage && self.stage(session) {
            Some(true)
        } else {
            None
        }
    }
}

fn show_group(ui: &mut Ui, title: &str, items: &[String]) {
    if !items.is_empty() {
        ui.strong(format!("{title} ({})", items.len()));
        for item in items {
            ui.label(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn changing_the_plan_requires_fresh_warning_approval() {
        let mut session = Session::default();
        let input =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/layout-references.bin");
        session.open(&input, None).unwrap();
        let mut review = DeleteReview::new(&session, vec![Target::Sensor(1)]);
        assert!(!review.can_stage());
        assert!(!review.stage(&mut session));
        assert!(!session.has_edits());
        review.allow_warnings = true;
        assert!(review.can_stage());
        review.cascade = true;
        review.refresh(&session);
        assert!(!review.allow_warnings);
        assert!(review.can_stage());
        assert!(review.effects.as_ref().unwrap().clears_widgets);
        review.cascade = false;
        review.refresh(&session);
        assert!(!review.can_stage());
        drop(review); // Cancel does not stage a change.
        assert!(!session.has_edits());
    }
}
