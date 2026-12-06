use crate::{Model, ReferenceStatus};
use serde::Serialize;
use std::collections::BTreeMap;

/// Offline checks of the decoded model. Coverage gaps and apparently unused
/// slots are separate from confirmed defects.
#[derive(Debug, Serialize)]
pub struct HealthReport {
    pub defects: Vec<HealthDefect>,
    pub coverage: Vec<String>,
    pub unused: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HealthDefect {
    DuplicateSportKey {
        slots: Vec<usize>,
        module: u8,
        band: u8,
        routing: u8,
        sub_id: u8,
        physical_id: u8,
        application_id: u16,
    },
    MissingReference {
        owner: String,
        field: String,
        target: String,
    },
}

impl HealthDefect {
    pub fn description(&self) -> String {
        match self {
            Self::DuplicateSportKey {
                slots, module, band, routing, sub_id, physical_id, application_id,
            } => format!(
                "Duplicate S.Port key in sensor slots {slots:?} (module {module}, band {band}, route {routing}, sub-ID {sub_id}, Physical ID {physical_id:02X}, Application ID {application_id:04X})"
            ),
            Self::MissingReference { field, target, .. } => {
                format!("{field} refers to missing {target}")
            }
        }
    }

    /// Model settings rows where the pilot can inspect the problem.
    pub fn fields(&self) -> Vec<String> {
        match self {
            Self::DuplicateSportKey { slots, .. } => slots
                .iter()
                .map(|slot| format!("telemetry.sensors[{slot}].application_id"))
                .collect(),
            Self::MissingReference { field, .. } => vec![field.clone()],
        }
    }
}

impl Model {
    pub fn health(&self) -> HealthReport {
        // Include pre-existing collisions. Export checks intentionally report
        // only conflicts introduced by edits.
        let mut keys = BTreeMap::new();
        for sensor in self.sensors() {
            keys.entry(sensor.key())
                .or_insert_with(Vec::new)
                .push(sensor.slot);
        }
        let mut defects = Vec::new();
        for ((module, band, routing, sub_id, physical_id, application_id), slots) in keys {
            if slots.len() > 1 {
                defects.push(HealthDefect::DuplicateSportKey {
                    slots,
                    module,
                    band,
                    routing,
                    sub_id,
                    physical_id,
                    application_id,
                });
            }
        }
        let graph = self.dependencies();
        for link in graph.links {
            if link.status == ReferenceStatus::Missing {
                defects.push(HealthDefect::MissingReference {
                    owner: link.owner,
                    field: link.field,
                    target: link.target,
                });
            }
        }
        HealthReport {
            defects,
            coverage: graph.notes,
            unused: graph.unused,
        }
    }
}
