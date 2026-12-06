use crate::sensor_management::labeled_input;
use eframe::egui::{self, Ui};
use ethos_model::fleet::{
    parse_application_id, parse_decimal_u8, parse_physical_id, parse_routing, FleetIndex,
    FleetModelSummary, FleetSearchReport, FleetSensor, SportFilter, UnreadableEntry,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub struct OpenFleetModel {
    pub model: FleetModelSummary,
    pub focus_slot: Option<usize>,
}

#[derive(Default)]
pub struct FleetSearch {
    pub open: bool,
    folder: Option<PathBuf>,
    pending: Option<Receiver<ethos_model::Result<FleetIndex>>>,
    index: Option<FleetIndex>,
    scan_id: u64,
    physical: String,
    application: String,
    module: String,
    band: String,
    routing: String,
    sub_id: String,
    report: Option<FleetSearchReport>,
    query_error: Option<String>,
    scan_error: Option<String>,
    open_error: Option<String>,
}

impl FleetSearch {
    pub fn report_open_error(&mut self, error: String) {
        self.open_error = Some(error);
    }

    fn scan(&mut self, path: PathBuf, ctx: egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.folder = Some(path.clone());
        self.pending = Some(receiver);
        self.index = None;
        self.report = None;
        self.scan_error = None;
        self.open_error = None;
        std::thread::spawn(move || {
            let _ = sender.send(FleetIndex::scan(&path));
            ctx.request_repaint();
        });
    }

    fn poll_scan(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(index)) => {
                self.scan_id += 1;
                self.index = Some(index);
                self.scan_error = None;
                self.refresh_report();
            }
            Ok(Err(error)) => {
                self.index = None;
                self.report = None;
                self.scan_error = Some(error.to_string());
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.scan_error = Some("The models folder scan stopped.".into());
            }
        }
        self.pending = None;
    }

    fn build_filter(&self) -> Result<Option<SportFilter>, String> {
        let optional = |text: &str,
                        parse: fn(&str) -> ethos_model::Result<u8>|
         -> Result<Option<u8>, String> {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                parse(trimmed).map(Some).map_err(|error| error.to_string())
            }
        };
        let physical_id = optional(&self.physical, parse_physical_id)?;
        let application_id = if self.application.trim().is_empty() {
            None
        } else {
            Some(parse_application_id(&self.application).map_err(|error| error.to_string())?)
        };
        let module = optional(&self.module, |text| parse_decimal_u8(text, "Module"))?;
        let band = optional(&self.band, |text| parse_decimal_u8(text, "Band"))?;
        let routing = optional(&self.routing, parse_routing)?;
        let sub_id = optional(&self.sub_id, |text| parse_decimal_u8(text, "Sub-ID"))?;

        let filter = SportFilter {
            physical_id,
            application_id,
            module,
            band,
            routing,
            sub_id,
        };
        if filter.is_empty() {
            if filter.has_route_filters() {
                return Err("Supply a Physical ID, an Application ID, or both.".into());
            }
            return Ok(None);
        }
        filter.validate().map_err(|error| error.to_string())?;
        Ok(Some(filter))
    }

    fn refresh_report(&mut self) {
        self.open_error = None;
        match self.build_filter() {
            Ok(Some(filter)) => {
                self.query_error = None;
                self.report = self
                    .index
                    .as_ref()
                    .and_then(|index| match index.find(&filter) {
                        Ok(report) => Some(report),
                        Err(error) => {
                            self.query_error = Some(error.to_string());
                            None
                        }
                    });
            }
            Ok(None) => {
                self.query_error = None;
                self.report = None;
            }
            Err(error) => {
                self.query_error = Some(error);
                self.report = None;
            }
        }
    }

    fn clear_filters(&mut self) {
        self.physical.clear();
        self.application.clear();
        self.module.clear();
        self.band.clear();
        self.routing.clear();
        self.sub_id.clear();
        self.refresh_report();
    }

    fn has_any_input(&self) -> bool {
        [
            &self.physical,
            &self.application,
            &self.module,
            &self.band,
            &self.routing,
            &self.sub_id,
        ]
        .iter()
        .any(|value| !value.trim().is_empty())
    }

    pub fn show(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Option<OpenFleetModel> {
        self.poll_scan();
        if !self.open {
            return None;
        }
        let mut choose_folder = false;
        let mut rescan = false;
        let modal = egui::Modal::new(egui::Id::unique("fleet_search")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).clamp(100.0, 720.0));
            ui.heading("Find S.Port sensor ID");
            ui.horizontal_wrapped(|ui| {
                choose_folder = ui
                    .add_enabled(
                        self.pending.is_none(),
                        egui::Button::new("Choose models folder…"),
                    )
                    .clicked();
                rescan = ui
                    .add_enabled(
                        self.folder.is_some() && self.pending.is_none(),
                        egui::Button::new("Rescan folder"),
                    )
                    .clicked();
            });
            if let Some(folder) = &self.folder {
                ui.label(folder.display().to_string());
            } else {
                ui.label("Scan a models folder, SD backup folder, or folder of backup ZIPs without modifying input files.");
            }
            if self.pending.is_some() {
                ui.label("Scanning models folder…");
            }

            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                changed |= labeled_input(ui, "Physical ID (hex)", &mut self.physical, true, 64.0)
                    .changed();
                changed |=
                    labeled_input(ui, "Application ID (hex)", &mut self.application, true, 76.0)
                        .changed();
                if ui
                    .add_enabled(self.has_any_input(), egui::Button::new("Clear"))
                    .clicked()
                {
                    self.clear_filters();
                }
            });
            ui.horizontal_wrapped(|ui| {
                changed |= labeled_input(ui, "Module", &mut self.module, true, 40.0).changed();
                changed |= labeled_input(ui, "Band", &mut self.band, true, 40.0).changed();
                changed |=
                    labeled_input(ui, "Routing (hex)", &mut self.routing, true, 46.0).changed();
                changed |= labeled_input(ui, "Sub-ID", &mut self.sub_id, true, 46.0).changed();
            });
            if changed {
                self.refresh_report();
            }

            for error in [&self.scan_error, &self.open_error, &self.query_error]
                .into_iter()
                .flatten()
            {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }

            let open_request = egui::ScrollArea::vertical()
                .id_salt("fleet_search_results")
                .max_height((ctx.content_rect().height() - 250.0).max(80.0))
                .show(ui, |ui| self.contents(ui))
                .inner;
            (ui.button("Close").clicked(), open_request)
        });

        if choose_folder {
            let mut dialog = rfd::FileDialog::new()
                .set_parent(frame)
                .set_title("Choose the models folder to scan");
            if let Some(folder) = &self.folder {
                dialog = dialog.set_directory(folder);
            }
            if let Some(path) = dialog.pick_folder() {
                self.scan(path, ctx.clone());
            }
        } else if rescan {
            if let Some(path) = self.folder.clone() {
                self.scan(path, ctx.clone());
            }
        } else if modal.inner.0 || modal.should_close() {
            self.open = false;
        }
        if modal.inner.1.is_some() {
            self.open_error = None;
        }
        modal.inner.1
    }

    fn contents(&self, ui: &mut Ui) -> Option<OpenFleetModel> {
        let Some(index) = &self.index else {
            return None;
        };
        let folder = index.root();
        let Some(report) = &self.report else {
            ui.label(format!(
                "Scanned {} {} ({} unreadable or unsupported). Enter a Physical ID (00–1B), an Application ID (hex), or both.",
                index.model_count(),
                plural(index.model_count(), "model", "models"),
                index.unreadable().len(),
            ));
            show_unreadable(ui, folder, index.unreadable(), self.scan_id, true);
            return None;
        };

        let slot_count = report.matched_slot_count();
        ui.label(format!(
            "Matched {} {} ({} {}) · {} unaffected · {} unreadable or unsupported",
            report.matched.len(),
            plural(report.matched.len(), "model", "models"),
            slot_count,
            plural(slot_count, "slot", "slots"),
            report.unaffected.len(),
            report.unreadable.len(),
        ));
        ui.separator();

        let mut open_request = None;
        ui.heading(format!("Matched models ({})", report.matched.len()));
        if report.matched.is_empty() {
            ui.label("No models in this folder use this S.Port identity.");
        }
        for (model_idx, matched) in report.matched.iter().enumerate() {
            let label = model_label(folder, &matched.model);
            ui.push_id(("fleet_matched", self.scan_id, model_idx), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&label);
                    ui.label(model_status_note(&matched.model));
                    if ui
                        .button("Open model")
                        .accessible_name(format!("Open model {label}"))
                        .clicked()
                    {
                        open_request = Some(OpenFleetModel {
                            model: matched.model.clone(),
                            focus_slot: matched.matches.first().map(|sensor| sensor.slot),
                        });
                    }
                });
                if !matched.model.warnings.is_empty() {
                    ui.collapsing(
                        format!("Model warnings ({})", matched.model.warnings.len()),
                        |ui| {
                            for warning in &matched.model.warnings {
                                ui.label(warning);
                            }
                        },
                    );
                }
                for (slot_idx, sensor) in matched.matches.iter().enumerate() {
                    ui.push_id(slot_idx, |ui| {
                        ui.indent(("slot", sensor.slot), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(sensor_detail(sensor));
                                if ui
                                    .button(format!("Open slot {}", sensor.slot))
                                    .accessible_name(format!(
                                        "Open {label} slot {} {}",
                                        sensor.slot, sensor.name
                                    ))
                                    .clicked()
                                {
                                    open_request = Some(OpenFleetModel {
                                        model: matched.model.clone(),
                                        focus_slot: Some(sensor.slot),
                                    });
                                }
                            });
                        });
                    });
                }
            });
            ui.separator();
        }

        egui::CollapsingHeader::new(format!("Unaffected models ({})", report.unaffected.len()))
            .id_salt(("fleet_unaffected", self.scan_id))
            .default_open(report.unaffected.len() <= 20)
            .show(ui, |ui| {
                if report.unaffected.is_empty() {
                    ui.label("None.");
                }
                for model in &report.unaffected {
                    ui.label(format!(
                        "{} · {} · {} {}",
                        model_label(folder, model),
                        model_status_note(model),
                        model.sport_sensor_count,
                        plural(model.sport_sensor_count, "S.Port sensor", "S.Port sensors"),
                    ));
                }
            });

        show_unreadable(ui, folder, &report.unreadable, self.scan_id, true);
        open_request
    }
}

fn show_unreadable(
    ui: &mut Ui,
    folder: &Path,
    entries: &[UnreadableEntry],
    scan_id: u64,
    default_open: bool,
) {
    egui::CollapsingHeader::new(format!(
        "Unreadable or unsupported files ({})",
        entries.len()
    ))
    .id_salt(("fleet_unreadable", scan_id))
    .default_open(default_open && !entries.is_empty())
    .show(ui, |ui| {
        if entries.is_empty() {
            ui.label("None.");
        }
        for entry in entries {
            ui.label(format!(
                "[{}] {}: {}",
                entry.kind,
                entry.label_under(folder),
                entry.reason
            ));
        }
    });
}

fn model_label(folder: &Path, model: &FleetModelSummary) -> String {
    let source = model.label_under(folder);
    if model.name.is_empty() {
        source
    } else {
        format!("{} · {source}", model.name)
    }
}

fn model_status_note(model: &FleetModelSummary) -> String {
    if model.archive_member.is_some() {
        format!("{} · Archive · Read only", model.board)
    } else if !model.editable {
        format!("{} · Read only", model.board)
    } else {
        model.board.clone()
    }
}

fn sensor_detail(sensor: &FleetSensor) -> String {
    let unit = sensor
        .unit
        .as_deref()
        .map(|unit| format!(" · [{unit}]"))
        .unwrap_or_default();
    let access = match (sensor.editable_physical_id, sensor.editable_application_id) {
        (true, true) => "editable: phys, app",
        (true, false) => "editable: phys only",
        (false, true) => "editable: app only",
        (false, false) => "read only",
    };
    format!(
        "Slot [{}] {} · Phys {:02X} · App {:04X} · {}{} · {access}",
        sensor.slot,
        sensor.name,
        sensor.physical_id,
        sensor.application_id,
        sensor.route_summary(),
        unit,
    )
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_filter_validation_and_clear_update_report() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut search = FleetSearch::default();
        search.folder = Some(fixtures.clone());
        search.index = Some(FleetIndex::scan(&fixtures).unwrap());

        search.physical = "03".into();
        search.application = "6803".into();
        search.refresh_report();
        assert!(search.query_error.is_none());
        let report = search.report.as_ref().unwrap();
        assert!(!report.matched.is_empty());

        search.physical = "1C".into();
        search.refresh_report();
        assert!(search.report.is_none());
        assert!(search
            .query_error
            .as_deref()
            .is_some_and(|message| message.contains("00 and 1B")));

        search.physical.clear();
        search.application.clear();
        search.module = "1".into();
        search.refresh_report();
        assert!(search.report.is_none());
        assert!(search
            .query_error
            .as_deref()
            .is_some_and(|message| message.contains("Physical ID")));

        search.clear_filters();
        assert!(search.query_error.is_none());
        assert!(search.report.is_none());
        assert!(!search.has_any_input());
    }
}
