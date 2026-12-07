use crate::session::{Session, Target};
use eframe::egui::{self, Ui};
use ethos_model::{Dependencies, DependencyLink, GraphFormat, HealthReport, ReferenceStatus};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

fn graph_export_menu(ui: &mut Ui, label: &str) -> Option<GraphFormat> {
    ui.menu_button(label, |ui| {
        for (label, format) in [
            ("Text (.txt)…", GraphFormat::Text),
            ("JSON (.json)…", GraphFormat::Json),
        ] {
            if ui.button(label).clicked() {
                ui.close();
                return Some(format);
            }
        }
        None
    })
    .inner
    .flatten()
}

fn save_graph(
    frame: &eframe::Frame,
    graph: &Dependencies,
    target: Option<&str>,
    format: GraphFormat,
) {
    let (filter, extension) = match format {
        GraphFormat::Text => ("Text", "txt"),
        GraphFormat::Json => ("JSON", "json"),
    };
    let prefix = if target.is_some() {
        "object-dependencies"
    } else {
        "dependencies"
    };
    if let Some(path) = rfd::FileDialog::new()
        .set_parent(frame)
        .set_title("Save dependency graph")
        .set_file_name(format!("{prefix}.{extension}"))
        .add_filter(filter, &[extension])
        .save_file()
    {
        let (level, message) = match graph.save_graph(&path, target, format) {
            Ok(()) => (rfd::MessageLevel::Info, format!("Saved {}", path.display())),
            Err(error) => (rfd::MessageLevel::Error, error.to_string()),
        };
        rfd::MessageDialog::new()
            .set_parent(frame)
            .set_title("Dependency graph export")
            .set_description(message)
            .set_level(level)
            .show();
    }
}

struct DependencyBrowser {
    graph: Dependencies,
    path: Vec<String>,
    incoming: bool,
    take_focus: bool,
}

impl DependencyBrowser {
    fn current(&self) -> &str {
        self.path.last().expect("dependency root")
    }

    fn links(&self) -> BTreeMap<&str, Vec<&DependencyLink>> {
        let mut groups = BTreeMap::<&str, Vec<_>>::new();
        for link in &self.graph.links {
            let (here, next) = if self.incoming {
                (&link.target, &link.owner)
            } else {
                (&link.owner, &link.target)
            };
            if here == self.current() {
                groups.entry(next).or_default().push(link);
            }
        }
        groups
    }

    fn follow(&mut self, next: String) {
        if let Some(index) = self.path.iter().position(|step| step == &next) {
            self.path.truncate(index + 1);
        } else {
            self.path.push(next);
        }
        self.take_focus = true;
    }

    fn show(&mut self, ui: &mut Ui) {
        ui.heading("Dependencies");
        ui.horizontal_wrapped(|ui| {
            let first = ui.radio_value(&mut self.incoming, false, "References");
            let second = ui.radio_value(&mut self.incoming, true, "Referenced by");
            if std::mem::take(&mut self.take_focus) {
                if self.incoming { second } else { first }.request_focus();
            }
        });

        let mut follow = None;
        egui::ScrollArea::vertical()
            .id_salt((self.current(), self.incoming))
            .max_height((ui.ctx().content_rect().height() - 230.0).max(60.0))
            .show(ui, |ui| {
                if self.path.len() > 1 {
                    let trail = self.path[..self.path.len() - 1]
                        .iter()
                        .map(|node| self.graph.label(node))
                        .collect::<Vec<_>>()
                        .join(" › ");
                    ui.label(format!("Visited · {trail}"));
                }
                ui.strong(self.graph.label(self.current()));
                let groups = self.links();
                if groups.is_empty() {
                    ui.label(if self.incoming {
                        "No known references to this object."
                    } else {
                        "No known references from this object."
                    });
                }
                for (next, links) in groups {
                    ui.separator();
                    if next == self.current() {
                        ui.label("This object references itself.");
                    } else {
                        if ui
                            .add(egui::Button::new(self.graph.label(next)).wrap())
                            .clicked()
                        {
                            follow = Some(next.to_owned());
                        }
                        if self.path.iter().any(|step| step == next) {
                            ui.label("Returns to an earlier step.");
                        }
                    }
                    for link in links {
                        match link.status {
                            ReferenceStatus::Resolved => {
                                ui.label(&link.field);
                            }
                            ReferenceStatus::Missing => {
                                ui.label(format!("{} · missing target", link.field));
                            }
                            ReferenceStatus::Unknown => {
                                ui.label(format!("{} · unresolved target", link.field));
                            }
                        }
                    }
                }
                coverage(ui, &self.graph.notes);
            });
        if let Some(child) = follow {
            self.follow(child);
        }
        if ui
            .add_enabled(self.path.len() > 1, egui::Button::new("Back"))
            .clicked()
        {
            self.path.pop();
            self.take_focus = true;
        }
    }
}

fn coverage(ui: &mut Ui, notes: &[String]) {
    ui.separator();
    ui.label("Only decoded model references are checked. Other uses may exist.");
    if !notes.is_empty() {
        ui.collapsing(format!("Coverage limits ({})", notes.len()), |ui| {
            for note in notes {
                ui.label(note);
            }
        });
    }
}

fn health_results(ui: &mut Ui, report: &HealthReport) -> Option<String> {
    let mut inspect = None;
    ui.strong(format!("Defects: {}", report.defects.len()));
    for defect in &report.defects {
        ui.separator();
        ui.label(defect.description());
        for path in defect.fields() {
            if ui
                .add(egui::Button::new(format!("Show {path}")).wrap())
                .clicked()
            {
                inspect = Some(path);
            }
        }
    }
    coverage(ui, &report.coverage);
    if !report.unused.is_empty() {
        ui.collapsing(
            format!(
                "Apparently unused ({}) · information only",
                report.unused.len()
            ),
            |ui| {
                ui.label(
                    "No known incoming references. Check for other uses before removing an object.",
                );
                for path in &report.unused {
                    if ui
                        .add(egui::Button::new(format!("Show {path}")).wrap())
                        .clicked()
                    {
                        inspect = Some(path.clone());
                    }
                }
            },
        );
    }
    inspect
}

#[derive(Default)]
pub struct Tools {
    dependencies: Option<DependencyBrowser>,
    health: Option<HealthReport>,
    validation: Option<Receiver<String>>,
    report: Option<(&'static str, String)>,
    focus_report: bool,
    restore_row_focus: bool,
}

impl Tools {
    pub fn take_row_focus(&mut self) -> bool {
        std::mem::take(&mut self.restore_row_focus)
    }

    pub fn open_dependencies(&mut self, session: &Session, target: &Target) {
        match session.dependencies(target) {
            Ok((root, graph)) => {
                self.dependencies = Some(DependencyBrowser {
                    graph,
                    path: vec![root],
                    incoming: false,
                    take_focus: true,
                });
            }
            Err(error) => self.set_report("Dependencies", error),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        frame: &eframe::Frame,
        session: &Session,
        selected: Option<&Target>,
    ) -> Option<String> {
        let ctx = ui.ctx().clone();
        let (dependencies_button, health_button, validation_button, export) = ui
            .horizontal_wrapped(|ui| {
                let dependencies =
                    ui.add_enabled(selected.is_some(), egui::Button::new("Dependencies"));
                let health = ui.button("Health check");
                let validation = ui.add_enabled(
                    session.last_export.is_some() && self.validation.is_none(),
                    egui::Button::new("Validate in ETHOS…"),
                );
                let export = graph_export_menu(ui, "Export graph…");
                (dependencies, health, validation, export)
            })
            .inner;

        if dependencies_button.clicked() {
            if let Some(target) = selected {
                self.open_dependencies(session, target);
            }
        }
        if health_button.clicked() {
            match session.health() {
                Ok(report) => self.health = Some(report),
                Err(message) => self.set_report("Model health", message),
            }
        }
        if let Some(format) = export {
            match session.dependency_graph() {
                Ok(graph) => save_graph(frame, &graph, None, format),
                Err(message) => self.set_report("Dependency graph export", message),
            }
        }
        if validation_button.clicked() {
            if let Some(path) = &session.last_export {
                if let Some(runtime) = rfd::FileDialog::new()
                    .set_parent(frame)
                    .set_title("Choose the extracted X20 Pro AW FCC simulator")
                    .pick_folder()
                {
                    self.validate(ctx.clone(), path.clone(), runtime);
                }
            }
        }
        if let Some(task) = &self.validation {
            let result = match task.try_recv() {
                Ok(report) => Some(report),
                Err(TryRecvError::Disconnected) => {
                    Some("The firmware validation worker stopped.".into())
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(report) = result {
                self.validation = None;
                self.set_report("ETHOS validation", report);
            } else {
                ui.label("Checking the saved copy in ETHOS…");
            }
        }

        let width = (ctx.content_rect().width() - 52.0).clamp(80.0, 560.0);
        if let Some(browser) = &mut self.dependencies {
            let modal =
                egui::Modal::new(egui::Id::unique("inspector_dependencies")).show(&ctx, |ui| {
                    ui.set_width(width);
                    browser.show(ui);
                    let export = graph_export_menu(ui, "Export this object's graph…");
                    (ui.button("Close").clicked(), export)
                });
            if let Some(format) = modal.inner.1 {
                save_graph(frame, &browser.graph, Some(browser.current()), format);
            }
            if modal.inner.0 || modal.should_close() {
                self.dependencies = None;
                self.restore_row_focus = true;
            }
        } else if let Some(report) = &self.health {
            let modal = egui::Modal::new(egui::Id::unique("inspector_health")).show(&ctx, |ui| {
                ui.set_width(width);
                ui.heading("Model health");
                let inspect = egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 160.0).max(60.0))
                    .show(ui, |ui| {
                        ui.label(if session.has_edits() {
                            "Current model with staged edits"
                        } else {
                            "Current model"
                        });
                        health_results(ui, report)
                    })
                    .inner;
                let close = ui.button("Close");
                if health_button.clicked() {
                    close.request_focus();
                }
                (inspect, close.clicked())
            });
            if modal.inner.0.is_some() || modal.inner.1 || modal.should_close() {
                self.health = None;
                if modal.inner.0.is_none() {
                    health_button.request_focus();
                }
                return modal.inner.0;
            }
        } else if let Some((title, message)) = &self.report {
            let modal =
                egui::Modal::new(egui::Id::unique("inspector_tool_report")).show(&ctx, |ui| {
                    ui.set_width(width);
                    ui.heading(*title);
                    egui::ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 160.0).max(60.0))
                        .show(ui, |ui| ui.label(message));
                    let close = ui.button("Close");
                    if std::mem::take(&mut self.focus_report) {
                        close.request_focus();
                    }
                    close.clicked()
                });
            if modal.inner || modal.should_close() {
                if *title == "ETHOS validation" {
                    validation_button.request_focus();
                } else if *title == "Model health" {
                    health_button.request_focus();
                } else {
                    self.restore_row_focus = true;
                }
                self.report = None;
            }
        }
        None
    }

    fn set_report(&mut self, title: &'static str, text: String) {
        self.report = Some((title, text));
        self.focus_report = true;
    }

    fn validate(&mut self, ctx: egui::Context, path: PathBuf, runtime: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.validation = Some(rx);
        std::thread::spawn(move || {
            let detail = ethos_model_validation::validate_in_ethos(
                &path,
                &runtime,
                &ethos_model_validation::default_adapter(),
            )
            .map(|report| report.to_string())
            .unwrap_or_else(|error| error.to_string());
            if tx.send(format!("{}\n\n{detail}", path.display())).is_ok() {
                ctx.request_repaint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_navigation_keeps_cycle_edges_visible_and_bounds_the_trail() {
        let link = |owner: &str, target: &str| DependencyLink {
            owner: owner.into(),
            field: format!("{owner}.source"),
            target: target.into(),
            status: ReferenceStatus::Resolved,
        };
        let mut browser = DependencyBrowser {
            graph: Dependencies {
                links: vec![
                    link("root", "second"),
                    link("second", "root"),
                    link("second", "second"),
                    link("second", "third"),
                ],
                ..Dependencies::default()
            },
            path: vec!["root".into()],
            incoming: false,
            take_focus: false,
        };
        browser.follow("second".into());
        assert_eq!(
            browser.links().into_keys().collect::<Vec<_>>(),
            ["root", "second", "third"]
        );
        browser.incoming = true;
        assert_eq!(browser.links()["root"][0].field, "root.source");
        browser.follow("root".into());
        assert_eq!(browser.path, ["root"]);
    }
}
