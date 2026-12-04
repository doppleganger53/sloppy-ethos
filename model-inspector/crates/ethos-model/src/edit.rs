use super::{crc16, Error, Model, Result, Sensor};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, SeekFrom, Write},
    ops::Range,
    path::Path,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Edit {
    pub slot: usize,
    pub physical_id: Option<u8>,
    pub application_id: Option<u16>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub path: String,
    pub before: String,
    pub after: String,
}
struct Patch {
    range: Range<usize>,
    bytes: Vec<u8>,
    change: Change,
}

impl Patch {
    fn new(field: &super::Field, bytes: Vec<u8>, after: String) -> Self {
        Self {
            range: field.range.clone(),
            bytes,
            change: Change {
                path: field.path.clone(),
                before: field.value.clone(),
                after,
            },
        }
    }
}

pub(crate) fn hex(text: &str, width: usize, path: &str) -> Result<u16> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if digits.is_empty() || digits.len() > width || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid(format!(
            "{path}: expected up to {width} hexadecimal digits"
        )));
    }
    u16::from_str_radix(digits, 16).map_err(|e| Error::Invalid(format!("{path}: {e}")))
}

impl Model {
    pub fn preview(&self, edits: &[Edit]) -> Result<Vec<Change>> {
        Ok(self.prepare(edits, true)?.1)
    }
    /// Serialize a verified telemetry ID edit set without publishing a file.
    pub fn serialize(&self, edits: &[Edit]) -> Result<Vec<u8>> {
        Ok(self.prepare(edits, true)?.0)
    }
    /// Prepare edits for review, including S.Port key conflicts that the user can override.
    pub fn prepare_for_review(&self, edits: &[Edit]) -> Result<(Self, Vec<Change>, Vec<String>)> {
        let (bytes, changes, warnings) = self.prepare(edits, false)?;
        Ok((Self::parse(&bytes)?, changes, warnings))
    }

    /// Save an already decoded model with the usual read-back and no-clobber checks.
    pub fn save_decoded_copy(&self, path: &Path) -> Result<()> {
        self.require_edit_support()?;
        Self::persist_copy(path, &self.bytes)
    }
    pub fn save_copy(&self, path: &Path, edits: &[Edit]) -> Result<()> {
        let (expected, _, _) = self.prepare(edits, true)?;
        Self::persist_copy(path, &expected)
    }

    pub(crate) fn persist_copy(path: &Path, expected: &[u8]) -> Result<()> {
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let write = || -> Result<()> {
            let mut temp = NamedTempFile::new_in(directory)?;
            temp.write_all(expected)?;
            temp.as_file().sync_all()?;
            let mut persisted = temp.reopen()?;
            persisted.seek(SeekFrom::Start(0))?;
            let mut read = Vec::new();
            persisted.read_to_end(&mut read)?;
            if read != expected {
                return Err(Error::Invalid(
                    "read-back differs from the verified edit preview".into(),
                ));
            }
            Self::parse(&read)?;
            temp.persist_noclobber(path)
                .map_err(|e| Error::Invalid(e.error.to_string()))?;
            Ok(())
        };
        write().map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
    }

    fn prepare(
        &self,
        edits: &[Edit],
        strict_keys: bool,
    ) -> Result<(Vec<u8>, Vec<Change>, Vec<String>)> {
        self.require_edit_support()?;
        let mut final_sensors = self.sensors.clone();
        let mut seen = BTreeSet::new();
        let mut patches = Vec::new();
        for edit in edits {
            let root = format!("telemetry.sensors[{}]", edit.slot);
            if edit.physical_id.is_none() && edit.application_id.is_none() {
                return Err(Error::Invalid(format!(
                    "{root}: supply a Physical or Application ID"
                )));
            }
            if let Some(v) = edit.physical_id {
                let path = format!("{root}.physical_id");
                if !seen.insert(path.clone()) {
                    return Err(Error::Invalid(format!(
                        "{path}: field staged more than once"
                    )));
                }
                let field = self.field(&path).ok_or_else(|| {
                    Error::Invalid(format!(
                        "{path}: this field has no verified same-format edit for this layout"
                    ))
                })?;
                if !field.editable {
                    return Err(Error::Invalid(format!(
                        "{path}: this field has no verified same-format edit for this layout"
                    )));
                }
                let sensor = final_sensors
                    .iter_mut()
                    .find(|s| field.range.start == s.range.start + 5)
                    .ok_or_else(|| {
                        Error::Invalid(format!(
                            "{path}: this field has no verified same-format edit for this layout"
                        ))
                    })?;
                if v > 0x1b {
                    return Err(Error::Invalid(format!(
                        "{path}: Physical ID must be in 00..1B"
                    )));
                }
                sensor.physical_id = v;
                let bytes = vec![v];
                if self.bytes[field.range.clone()] != bytes {
                    patches.push(Patch::new(field, bytes, format!("{v:02X}")));
                }
            }
            if let Some(v) = edit.application_id {
                let path = format!("{root}.application_id");
                if !seen.insert(path.clone()) {
                    return Err(Error::Invalid(format!(
                        "{path}: field staged more than once"
                    )));
                }
                let field = self.field(&path).ok_or_else(|| {
                    Error::Invalid(format!(
                        "{path}: this field has no verified same-format edit for this layout"
                    ))
                })?;
                let sensor = final_sensors
                    .iter_mut()
                    .find(|s| field.range.start == s.range.start + 6)
                    .ok_or_else(|| {
                        Error::Invalid(format!(
                            "{path}: this field has no verified same-format edit for this layout"
                        ))
                    })?;
                if !field.editable {
                    if field.typed == super::Value::Integer(v.into()) {
                        continue;
                    }
                    return Err(Error::Invalid(format!(
                        "{path}: this Application ID has no verified same-meaning replacement"
                    )));
                }
                if v != sensor.application_id
                    && !sensor
                        .application_id_range()
                        .is_some_and(|range| range.contains(&v))
                {
                    return Err(Error::Invalid(format!(
                        "{path}: changing {:04X} to {v:04X} has no verified same-meaning sensor encoding",
                        sensor.application_id
                    )));
                }
                sensor.application_id = v;
                let bytes = v.to_le_bytes().to_vec();
                if self.bytes[field.range.clone()] != bytes {
                    patches.push(Patch::new(field, bytes, format!("{v:04X}")));
                }
            }
        }
        let warnings = key_conflicts(&self.sensors, &final_sensors);
        if strict_keys && !warnings.is_empty() {
            return Err(Error::Invalid(warnings[0].clone()));
        }
        patches.sort_by_key(|p| p.range.start);
        let mut result = Vec::with_capacity(self.bytes.len());
        let mut offset = 0;
        for patch in &patches {
            if patch.range.start < offset {
                return Err(Error::Invalid(format!(
                    "{}: overlapping edit",
                    patch.change.path
                )));
            }
            result.extend_from_slice(&self.bytes[offset..patch.range.start]);
            result.extend_from_slice(&patch.bytes);
            offset = patch.range.end;
        }
        result.extend_from_slice(&self.bytes[offset..]);
        let len = u32::try_from(result.len() - 16)
            .map_err(|_| Error::Invalid("header.payload_length: result exceeds u32".into()))?;
        result[8..12].copy_from_slice(&len.to_le_bytes());
        let crc = crc16(&result[16..]);
        result[14..16].copy_from_slice(&crc.to_le_bytes());
        let reopened = Self::parse(&result)?;
        self.verify_unverified_region(&reopened)?;
        if reopened.sensors.len() != final_sensors.len()
            || reopened.sensors.iter().zip(&final_sensors).any(|(a, b)| {
                a.slot != b.slot
                    || a.name != b.name
                    || a.key() != b.key()
                    || a.range.len() != b.range.len()
            })
        {
            return Err(Error::Invalid(
                "telemetry: reopening the edited copy changed the verified record layout or identities"
                    .into(),
            ));
        }
        for patch in &patches {
            if !reopened
                .fields
                .iter()
                .any(|f| f.path == patch.change.path && f.value == patch.change.after)
            {
                return Err(Error::Invalid(format!(
                    "{}: requested value did not survive reopening",
                    patch.change.path
                )));
            }
        }
        Ok((
            result,
            patches.into_iter().map(|p| p.change).collect(),
            warnings,
        ))
    }

    pub(crate) fn verify_unverified_region(&self, reopened: &Self) -> Result<()> {
        match (&self.unverified, &reopened.unverified) {
            (None, None) => {}
            (Some(old), Some(new))
                if old.path == new.path
                    && old.reason == new.reason
                    && old.offset as i64 - old.bytes.start as i64
                        == new.offset as i64 - new.bytes.start as i64
                    && self.bytes[old.bytes.clone()] == reopened.bytes[new.bytes.clone()] => {}
            (old, new) => {
                let path = old
                    .as_ref()
                    .or(new.as_ref())
                    .expect("at least one unknown region")
                    .path
                    .as_str();
                return Err(Error::Invalid(format!(
                    "{path}: editing would change the unverified structure or its contents"
                )));
            }
        }
        Ok(())
    }
}

fn key_conflicts(before: &[Sensor], after: &[Sensor]) -> Vec<String> {
    let mut keys = BTreeMap::new();
    for (old, new) in before.iter().zip(after) {
        keys.entry(new.key())
            .or_insert_with(Vec::new)
            .push((old, new));
    }
    keys.into_iter()
        .filter(|(key, rows)| rows.len() > 1 && rows.iter().any(|(s, _)| s.key() != *key))
        .map(|(key, rows)| {
            let slots = rows
                .iter()
                .map(|(_, s)| s.slot.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "Telemetry slots {slots} would share a duplicate S.Port key (Physical {:02X}, Application {:04X})",
                key.4, key.5
            )
        })
        .collect()
}
