use crate::session::{Session, Target};
use eframe::egui::{self, Ui};
use ethos_model::Dependencies;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

struct DependencyBrowser {
    graph: Dependencies,
    path: Vec<String>,
    incoming: bool,
    take_focus: bool,
}

impl DependencyBrowser {
    fn links(&self) -> impl Iterator<Item = &String> {
        let edges = if self.incoming {
            &self.graph.incoming
        } else {
            &self.graph.outgoing
        };
        edges
            .get(self.path.last().expect("dependency root"))
            .into_iter()
            .flatten()
            .filter(|next| !self.path.contains(next))
    }

    fn show(&mut self, ui: &mut Ui) {
        ui.heading("Dependencies");
        let previous_direction = self.incoming;
        ui.horizontal_wrapped(|ui| {
            let first = ui.radio_value(&mut self.incoming, false, "References");
            if std::mem::take(&mut self.take_focus) {
                first.request_focus();
            }
            ui.radio_value(&mut self.incoming, true, "Referenced by");
        });

        if self.incoming != previous_direction {
            self.path.truncate(1);
        }
        let mut follow = None;
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 230.0).max(60.0))
            .show(ui, |ui| {
                if self.path.len() > 1 {
                    let trail = self.path[..self.path.len() - 1]
                        .iter()
                        .map(|node| self.graph.label(node))
                        .collect::<Vec<_>>()
                        .join(" → ");
                    ui.label(trail);
                }
                ui.strong(self.graph.label(self.path.last().expect("dependency root")));
                let mut shown = false;
                for next in self.links() {
                    shown = true;
                    if ui
                        .add(egui::Button::new(self.graph.label(next)).wrap())
                        .clicked()
                    {
                        follow = Some(next.clone());
                    }
                }
                if !shown {
                    ui.label(if self.incoming {
                        "No further decoded objects reference this object."
                    } else {
                        "No further decoded references from this object."
                    });
                }
                if !self.graph.notes.is_empty() {
                    ui.collapsing("Dependency coverage", |ui| {
                        for note in &self.graph.notes {
                            ui.label(note);
                        }
                    });
                }
            });
        if let Some(child) = follow {
            self.path.push(child);
        }
        if ui
            .add_enabled(self.path.len() > 1, egui::Button::new("Back"))
            .clicked()
        {
            self.path.pop();
        }
    }
}

#[derive(Default)]
pub struct Tools {
    dependencies: Option<DependencyBrowser>,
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
    ) {
        let ctx = ui.ctx().clone();
        let (dependencies_button, validation_button) = ui
            .horizontal_wrapped(|ui| {
                let dependencies =
                    ui.add_enabled(selected.is_some(), egui::Button::new("Dependencies"));
                let validation = ui.add_enabled(
                    session.last_export.is_some() && self.validation.is_none(),
                    egui::Button::new("Validate in ETHOS…"),
                );
                (dependencies, validation)
            })
            .inner;

        if dependencies_button.clicked() {
            if let Some(target) = selected {
                self.open_dependencies(session, target);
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
                    ui.button("Close").clicked()
                });
            if modal.inner || modal.should_close() {
                self.dependencies = None;
                self.restore_row_focus = true;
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
                } else {
                    self.restore_row_focus = true;
                }
                self.report = None;
            }
        }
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
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn dependency_navigation_omits_ancestors_but_keeps_other_links() {
        let browser = DependencyBrowser {
            graph: Dependencies {
                names: BTreeMap::new(),
                outgoing: BTreeMap::from([(
                    "second".into(),
                    BTreeSet::from(["root".into(), "second".into(), "third".into()]),
                )]),
                incoming: BTreeMap::new(),
                notes: vec![],
            },
            path: vec!["root".into(), "second".into()],
            incoming: false,
            take_focus: false,
        };
        assert_eq!(
            browser.links().map(String::as_str).collect::<Vec<_>>(),
            ["third"]
        );
    }
}
