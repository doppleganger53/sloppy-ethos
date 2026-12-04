#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui::{self, Key, Modifiers, RichText, Ui};
use ethos_model::{Difference, Model, compare};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Comparison {
    current: Option<(PathBuf, Model)>,
    earlier: Option<PathBuf>,
    rows: Vec<Difference>,
}

impl Comparison {
    fn open(&mut self, path: &Path) -> Result<(), String> {
        let model = Model::open(path).map_err(|e| e.to_string())?;
        *self = Self {
            current: Some((path.to_owned(), model)),
            ..Self::default()
        };
        Ok(())
    }

    fn compare(&mut self, path: &Path) -> Result<(), String> {
        let (_, current) = self.current.as_ref().ok_or("Open a current model first.")?;
        let backup = Model::open(path).map_err(|e| e.to_string())?;
        self.rows = compare(&backup, current);
        self.rows.sort_by(|a, b| {
            (a.section == "File", &a.section).cmp(&(b.section == "File", &b.section))
        });
        self.earlier = Some(path.to_owned());
        Ok(())
    }
}

#[derive(Default)]
struct Inspector {
    comparison: Comparison,
    filter: String,
    error: Option<String>,
}

impl Inspector {
    fn from_paths(paths: &[PathBuf]) -> Self {
        let mut app = Self::default();
        let result = match paths {
            [] => Ok(()),
            [current] => app.comparison.open(current),
            [earlier, current] => app
                .comparison
                .open(current)
                .and_then(|()| app.comparison.compare(earlier)),
            _ => Err(
                "Open one current model or an earlier backup followed by the current model.".into(),
            ),
        };
        app.error = result.err();
        app
    }

    fn file_row(&mut self, ui: &mut Ui, frame: &eframe::Frame, earlier: bool, shortcut: bool) {
        let (button, title, path) = if earlier {
            (
                "Compare earlier backup…",
                "Choose the earlier backup to compare",
                self.comparison.earlier.as_ref(),
            )
        } else {
            (
                "Open current model…",
                "Choose the current model",
                self.comparison.current.as_ref().map(|(path, _)| path),
            )
        };
        let enabled = !earlier || self.comparison.current.is_some();
        let clicked = ui
            .horizontal_wrapped(|ui| {
                let response = ui.add_enabled(enabled, egui::Button::new(button));
                if let Some(path) = path {
                    ui.label(path.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(path.display().to_string());
                }
                response.clicked()
            })
            .inner;
        if (clicked || shortcut) && enabled {
            let mut chooser = rfd::FileDialog::new()
                .set_parent(frame)
                .set_title(title)
                .add_filter("ETHOS model", &["bin"]);
            if let Some(folder) = path.and_then(|p| p.parent()) {
                chooser = chooser.set_directory(folder);
            }
            if let Some(selected) = chooser.pick_file() {
                let result = if earlier {
                    self.comparison.compare(&selected)
                } else {
                    self.comparison.open(&selected)
                };
                if result.is_ok() {
                    self.filter.clear();
                }
                self.error = result.err();
            }
        }
    }

    fn differences(&mut self, ui: &mut Ui, focus_filter: bool) {
        ui.heading("Differences");
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if self.comparison.earlier.is_none() {
            ui.label(if self.comparison.current.is_some() {
                "Choose an earlier backup to compare its stored values with the current model."
            } else {
                "Open the current model, then choose its earlier backup."
            });
            return;
        }
        let response = ui
            .horizontal(|ui| {
                let label = ui.label("Filter changes");
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .desired_width((ui.available_width() - 10.0).min(375.0)),
                )
                .labelled_by(label.id)
            })
            .inner;
        if focus_filter {
            response.request_focus();
        }
        let query = self.filter.trim().to_lowercase();
        let filtered: Vec<_> = self
            .comparison
            .rows
            .iter()
            .filter(|r| matches_filter(r, &query))
            .collect();
        let total = self.comparison.rows.len();
        ui.label(format!("{} of {total} changes", filtered.len()));
        ui.separator();
        if filtered.is_empty() {
            ui.label(if total == 0 {
                "The two models have identical decoded settings."
            } else {
                "No changes match this filter."
            });
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for group in filtered.chunk_by(|a, b| a.section == b.section) {
                    ui.add_space(6.0);
                    ui.strong(&group[0].section);
                    let wide = ui.available_width() >= 740.0;
                    if wide {
                        wide_row(
                            ui,
                            ["Field", "Earlier backup", "Current model", "Change"],
                            true,
                        );
                    }
                    for r in group {
                        let kind = r.kind.to_string();
                        let cells = [
                            r.path.as_str(),
                            r.before.as_deref().unwrap_or("—"),
                            r.after.as_deref().unwrap_or("—"),
                            &kind,
                        ];
                        if wide {
                            wide_row(ui, cells, false);
                        } else {
                            ui.strong(cells[0]);
                            ui.label(format!("Earlier backup: {}", cells[1]));
                            ui.label(format!("Current model: {}", cells[2]));
                            ui.label(cells[3]);
                        }
                        ui.separator();
                    }
                }
            });
    }
}

fn matches_filter(row: &Difference, query: &str) -> bool {
    query.is_empty()
        || [
            &row.path,
            &row.section,
            &row.kind.to_string(),
            row.before.as_deref().unwrap_or(""),
            row.after.as_deref().unwrap_or(""),
        ]
        .iter()
        .any(|value| value.to_lowercase().contains(query))
}

fn wide_row(ui: &mut Ui, cells: [&str; 4], header: bool) {
    let width = ui.available_width() - 3.0 * ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        for (text, share) in cells.into_iter().zip([0.43, 0.21, 0.21, 0.15]) {
            ui.vertical(|ui| {
                ui.set_width(width * share);
                let text = RichText::new(text);
                ui.add(egui::Label::new(if header { text.strong() } else { text }).wrap());
            });
        }
    });
}

impl eframe::App for Inspector {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let (open, compare, filter) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::CTRL, Key::O),
                i.consume_key(Modifiers::CTRL, Key::B),
                i.consume_key(Modifiers::CTRL, Key::F),
            )
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(16))
            .show(ui, |ui| {
                self.file_row(ui, frame, false, open);
                self.file_row(ui, frame, true, compare);
                ui.add_space(10.0);
                self.differences(ui, filter);
            });
    }
}

fn main() -> eframe::Result {
    let paths: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([360.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ETHOS Differences (egui prototype)",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(Inspector::from_paths(&paths)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_fixture_diff_survives_unsuccessful_replacement() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let before = fixtures.join("throttle-before.bin");
        let after = fixtures.join("throttle-after.bin");
        let mut app = Inspector::from_paths(&[before.clone(), after.clone()]);
        assert!(app.error.is_none());
        assert_eq!(
            app.comparison
                .rows
                .iter()
                .filter(|row| matches_filter(row, "application_id")
                    && row.before.as_deref() == Some("6803")
                    && row.after.as_deref() == Some("6802"))
                .count(),
            4
        );
        let missing = fixtures.join("does-not-exist.bin");
        assert!(app.comparison.compare(&missing).is_err());
        assert!(app.comparison.open(&missing).is_err());
        assert_eq!(app.comparison.earlier.as_ref(), Some(&before));
        assert_eq!(app.comparison.current.as_ref().unwrap().0, after);
        app.comparison.open(&before).unwrap();
        assert!(app.comparison.earlier.is_none() && app.comparison.rows.is_empty());
    }
}
