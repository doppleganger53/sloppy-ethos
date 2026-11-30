use super::{Error, Field, Model, Result, Sensor, Value};
use std::ops::Range;
pub(crate) struct Cursor<'a> {
    pub data: &'a [u8],
    pub pos: usize,
    pub path: String,
    pub records: Vec<super::dependencies::Record>,
    pub references: Vec<super::dependencies::Reference>,
}
impl<'a> Cursor<'a> {
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|end| *end <= self.data.len())
            .ok_or_else(|| {
                Error::Invalid(format!(
                    "{}: truncated field at 0x{:X} (needs {n} bytes)",
                    self.path, self.pos
                ))
            })?;
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }
    pub fn word(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    pub fn dword(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn text(&mut self) -> Result<(Range<usize>, String)> {
        self.limited_text(u8::MAX)
    }
    pub fn limited_text(&mut self, limit: u8) -> Result<(Range<usize>, String)> {
        let p = self.pos;
        let n = self.byte()?;
        if n > limit {
            return Err(Error::Invalid(format!(
                "{}: string length {n} at 0x{p:X} exceeds the {limit}-byte field",
                self.path
            )));
        }
        let bytes = self.bytes(n.into())?;
        let s =
            std::str::from_utf8(bytes).map_err(|_| self.unsupported("non-UTF-8 display text"))?;
        Ok((p..self.pos, s.into()))
    }
    pub fn unsupported(&self, why: &str) -> Error {
        Error::Unsupported {
            path: self.path.clone(),
            offset: self.pos,
            reason: why.into(),
        }
    }
    pub fn source(&mut self) -> Result<(Range<usize>, Value, String)> {
        let p = self.pos;
        let cat = self.byte()?;
        let (v, s) = match cat {
            0 => (Value::Absent, "None".into()),
            0x80 => (Value::Integer(0), "0".into()),
            0x81 => {
                let n = i8::from_le_bytes([self.byte()?]);
                (Value::Integer(n.into()), n.to_string())
            }
            0x82 => {
                let n = i16::from_le_bytes(self.bytes(2)?.try_into().unwrap());
                (Value::Integer(n.into()), n.to_string())
            }
            0x83 => {
                let n = i32::from_le_bytes(self.bytes(4)?.try_into().unwrap());
                (Value::Integer(n.into()), n.to_string())
            }
            1..=0x1d => {
                let options = self.byte()?;
                let member = self.word()?;
                let prefix = match cat {
                    1 if options == 0 && member == 0 => Some("Always on"),
                    8 => Some("Analog"),
                    9 => Some("Switch"),
                    10 => Some("Switch position"),
                    12 => Some("Function switch"),
                    13 => Some("Logic switch"),
                    14 => Some("Trim"),
                    15 => Some("Trim position"),
                    16 => Some("Output channel"),
                    17 => Some("Variable"),
                    18 => Some("Gyro"),
                    19 => Some("Gyro switch"),
                    20 => Some("Trainer"),
                    21 => Some("Timer slot"),
                    22 => Some("Telemetry slot"),
                    23 => Some("Telemetry alive"),
                    24 => Some("Flight mode"),
                    25 => Some("Flight value"),
                    26 => Some("System"),
                    27 => Some("System event"),
                    29 => Some("Lua source"),
                    _ => None,
                };
                let s = match prefix {
                    Some("Always on") => "Always on".into(),
                    Some(name) => format!("{name} {member} (options {options})"),
                    None => format!("Category {cat}, member {member}, options {options}"),
                };
                (
                    Value::Source {
                        category: cat,
                        options,
                        member,
                    },
                    s,
                )
            }
            _ => return Err(self.unsupported(&format!("source encoding {cat:02X}"))),
        };
        if let Value::Source {
            category, member, ..
        } = v
        {
            if let Some(reference) = super::dependencies::Reference::source(p, category, member) {
                self.references.push(reference);
            }
        }
        Ok((p..self.pos, v, s))
    }
    pub fn record(&mut self, path: String, start: usize) {
        self.records.push(super::dependencies::Record {
            path,
            range: start..self.pos,
        });
    }
    pub fn curve_reference(&mut self, start: usize, selector: u8) {
        self.references
            .push(super::dependencies::Reference::curve(start, selector - 2));
    }
    pub fn count(&mut self, max: u16) -> Result<usize> {
        let n = self.word()?;
        if n > max {
            return Err(self.unsupported(&format!("collection count {n} exceeds {max}")));
        }
        Ok(n.into())
    }
}
fn display_unit_label(unit: u8) -> Option<&'static str> {
    Some(match unit {
        0 => "None",
        1 => "mV",
        2 => "V",
        3 => "mA",
        4 => "A",
        5 => "mAh",
        6 => "Ah",
        7 => "mW",
        8 => "W",
        9 => "cm",
        10 => "m",
        11 => "km",
        12 => "ft",
        13 => "cm/s",
        14 => "m/s",
        15 => "m/min",
        16 => "ft/s",
        17 => "ft/min",
        18 => "km/h",
        19 => "mph",
        20 => "kt",
        21 => "°C",
        22 => "°F",
        23 => "%",
        24 => "us",
        25 => "ms",
        26 => "s",
        27 => "min",
        28 => "h",
        29 => "dB",
        30 => "dBm",
        31 => "Hz",
        32 => "MHz",
        33 => "G",
        34 => "°",
        35 => "rad",
        36 => "mL",
        37 => "mL/min",
        38 => "mL/pulse",
        39 => "RPM",
        40 => "°/s",
        41 => "Pa",
        42 => "kPa",
        43 => "MPa",
        44 => "bar",
        45 => "PSI",
        _ => return None,
    })
}

fn read_telemetry(
    cur: &mut Cursor<'_>,
    fields: &mut Vec<Field>,
    sensors: &mut Vec<Sensor>,
) -> Result<()> {
    cur.path = "telemetry.sensors".into();
    let p = cur.pos;
    let count = cur.word()?;
    fields.push(Field::number(
        "Telemetry",
        "telemetry.sensors.count",
        p..cur.pos,
        count,
    ));
    for slot in 0..usize::from(count) {
        let start = cur.pos;
        let root = format!("telemetry.sensors[{slot}]");
        cur.path = root.clone();
        let key = cur.bytes(8)?;
        let tag = key[0];
        let subtype = key[1];
        if tag > 2 {
            return Err(cur.unsupported(&format!("unknown sensor variant {tag}")));
        }
        let (name_range, name) = cur.limited_text(15)?;
        let common_start = cur.pos;
        let unit = cur.byte()?;
        let decimals = cur.byte()?;
        let flags = cur.byte()?;
        let limits = cur.bytes(8)?;
        let (reset, v, display) = cur.source()?;
        fields.push(super::prefix::enumeration(
            "Telemetry",
            format!("{root}.variant"),
            start..start + 1,
            tag.into(),
            match tag {
                0 => Some("S.Port"),
                1 => Some("Calculated"),
                2 => Some("DIY"),
                _ => None,
            },
        ));
        fields.push(
            Field::new(
                "Telemetry",
                format!("{root}.name"),
                name_range,
                Value::Text(name.clone()),
                name.clone(),
                false,
            )
            .writable(super::EditFormat::Label15),
        );
        fields.push(super::prefix::enumeration(
            "Telemetry",
            format!("{root}.display_unit"),
            common_start..common_start + 1,
            unit.into(),
            display_unit_label(unit),
        ));
        fields.push(Field::number(
            "Telemetry",
            format!("{root}.display_decimals"),
            common_start + 1..common_start + 2,
            decimals,
        ));
        fields.push(Field::number(
            "Telemetry",
            format!("{root}.flags"),
            common_start + 2..common_start + 3,
            flags,
        ));
        for (index, label) in ["minimum", "maximum"].into_iter().enumerate() {
            let at = common_start + 3 + index * 4;
            let val = i32::from_le_bytes(limits[index * 4..index * 4 + 4].try_into().unwrap());
            fields.push(Field::number(
                "Telemetry",
                format!("{root}.{label}"),
                at..at + 4,
                val,
            ));
        }
        fields.push(Field::new(
            "Telemetry",
            format!("{root}.reset_source"),
            reset,
            v,
            display,
            false,
        ));
        let suffix_start = cur.pos;
        match (tag, subtype) {
            (0, module) => {
                let app = u16::from_le_bytes([key[6], key[7]]);
                let n = super::sport_catalog::sport_suffix(app, key[4]).ok_or_else(|| {
                    cur.unsupported(&format!(
                        "S.Port Application ID {app:04X}, sub-ID {}",
                        key[4]
                    ))
                })?;
                cur.bytes(n)?;
                for (i, label) in ["module", "band", "routing", "sub_id"]
                    .into_iter()
                    .enumerate()
                {
                    fields.push(Field::number(
                        "Telemetry",
                        format!("{root}.{label}"),
                        start + i + 1..start + i + 2,
                        key[i + 1],
                    ));
                }
                let phys = key[5];
                if phys > 0x1b {
                    return Err(cur.unsupported(&format!("Physical ID {phys:02X} outside 00..1B")));
                }
                fields.push(Field::new(
                    "Telemetry",
                    format!("{root}.physical_id"),
                    start + 5..start + 6,
                    Value::Integer(phys.into()),
                    format!("{phys:02X}"),
                    true,
                ));
                fields.push(Field::new(
                    "Telemetry",
                    format!("{root}.application_id"),
                    start + 6..start + 8,
                    Value::Integer(app.into()),
                    format!("{app:04X}"),
                    super::sport_catalog::application_range(app, key[4]).is_some(),
                ));
                if suffix_start < cur.pos {
                    fields.push(Field::opaque(
                        "Telemetry",
                        format!("{root}.parameters"),
                        suffix_start..cur.pos,
                    ));
                }
                sensors.push(Sensor {
                    slot,
                    name,
                    module,
                    band: key[2],
                    routing: key[3],
                    sub_id: key[4],
                    physical_id: phys,
                    application_id: app,
                    range: start..cur.pos,
                });
            }
            (1, _) => {
                fields.push(super::prefix::enumeration(
                    "Telemetry",
                    format!("{root}.formula"),
                    start + 1..start + 2,
                    subtype.into(),
                    match subtype {
                        0 => Some("Consumption"),
                        1 => Some("Distance"),
                        2 => Some("Trip"),
                        3 => Some("Multi LiPo"),
                        4 => Some("Percent"),
                        5 => Some("Power"),
                        6 => Some("Custom"),
                        _ => None,
                    },
                ));
                fields.push(Field::opaque(
                    "Telemetry",
                    format!("{root}.key_reserved"),
                    start + 2..start + 8,
                ));
                match subtype {
                    0 | 2 => {
                        super::prefix::source(cur, fields, "Telemetry", &format!("{root}.source"))?;
                        let flag = super::prefix::on_off(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.persistent"),
                            false,
                        )?;
                        if flag > 1 {
                            return Err(cur.unsupported("calculated persistence flag"));
                        }
                        if flag == 1 {
                            let at = cur.pos;
                            let val = cur.dword()? as i32;
                            fields.push(Field::number(
                                "Telemetry",
                                format!("{root}.stored_value"),
                                at..cur.pos,
                                val,
                            ));
                        }
                    }
                    1 => {
                        super::prefix::source(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.gps_source"),
                        )?;
                        super::prefix::source(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.altitude_source"),
                        )?;
                        let flag = super::prefix::on_off(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.persistent"),
                            false,
                        )?;
                        if flag != 0 {
                            return Err(cur.unsupported("persistent distance sensor origin bytes"));
                        }
                    }
                    3 => {
                        let n = super::prefix::byte(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.sources.count"),
                        )?;
                        if n > 4 {
                            return Err(cur.unsupported("multi LiPo source count exceeds 4"));
                        }
                        for j in 0..n {
                            super::prefix::source(
                                cur,
                                fields,
                                "Telemetry",
                                &format!("{root}.sources[{j}]"),
                            )?;
                        }
                    }
                    4 => {
                        super::prefix::source(cur, fields, "Telemetry", &format!("{root}.source"))?;
                        let invert = super::prefix::on_off(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.invert"),
                            false,
                        )?;
                        if invert > 1 {
                            return Err(cur.unsupported("percent sensor invert flag"));
                        }
                    }
                    5 => {
                        super::prefix::source(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.voltage_source"),
                        )?;
                        super::prefix::source(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.current_source"),
                        )?;
                    }
                    6 => {
                        super::prefix::source(
                            cur,
                            fields,
                            "Telemetry",
                            &format!("{root}.first_source"),
                        )?;
                        let at = cur.pos;
                        let n = cur.word()?;
                        fields.push(Field::number(
                            "Telemetry",
                            format!("{root}.operations.count"),
                            at..cur.pos,
                            n,
                        ));
                        for i in 0..n {
                            super::prefix::source(
                                cur,
                                fields,
                                "Telemetry",
                                &format!("{root}.operations[{i}].source"),
                            )?;
                            let op_at = cur.pos;
                            let op = cur.byte()?;
                            fields.push(super::prefix::enumeration(
                                "Telemetry",
                                format!("{root}.operations[{i}].operator"),
                                op_at..cur.pos,
                                op.into(),
                                match op {
                                    0 => Some("Add"),
                                    _ => None,
                                },
                            ));
                        }
                    }
                    _ => {
                        return Err(cur.unsupported(&format!("calculated sensor subtype {subtype}")))
                    }
                }
            }
            (2, _) => {
                for (i, label) in ["module", "band", "routing", "sub_id"]
                    .into_iter()
                    .enumerate()
                {
                    fields.push(Field::number(
                        "Telemetry",
                        format!("{root}.{label}"),
                        start + i + 1..start + i + 2,
                        key[i + 1],
                    ));
                }
                let phys = key[5];
                fields.push(Field::new(
                    "Telemetry",
                    format!("{root}.physical_id"),
                    start + 5..start + 6,
                    Value::Integer(phys.into()),
                    format!("{phys:02X}"),
                    false,
                ));
                let app = u16::from_le_bytes([key[6], key[7]]);
                fields.push(Field::new(
                    "Telemetry",
                    format!("{root}.application_id"),
                    start + 6..start + 8,
                    Value::Integer(app.into()),
                    format!("{app:04X}"),
                    false,
                ));
                let delay_at = cur.pos;
                let lost_delay = cur.word()?;
                fields.push(Field::number(
                    "Telemetry",
                    format!("{root}.lost_delay"),
                    delay_at..cur.pos,
                    lost_delay,
                ));
                let rest_at = cur.pos;
                cur.bytes(10)?;
                fields.push(Field::opaque(
                    "Telemetry",
                    format!("{root}.parameters"),
                    rest_at..cur.pos,
                ));
            }
            _ => unreachable!(),
        }
        cur.record(root, start);
    }
    Ok(())
}

pub(crate) fn decode(model: &mut Model) -> Result<()> {
    // The firmware writes the model runtime last, outside every variable-length collection.
    let end = model
        .bytes
        .len()
        .checked_sub(4)
        .filter(|&n| n >= 19)
        .ok_or_else(|| Error::Invalid("model: missing model settings or runtime counter".into()))?;
    let mut cur = Cursor {
        data: &model.bytes[..end],
        pos: 16,
        path: "model".into(),
        records: Vec::new(),
        references: Vec::new(),
    };
    let mut fields = Vec::new();
    let mut sensors = Vec::new();
    let result = super::prefix::decode(&mut cur, &mut fields, &mut model.curve_ranges)
        .and_then(|()| read_telemetry(&mut cur, &mut fields, &mut sensors));
    let incomplete = match result {
        Ok(()) => {
            let issue = match super::sections_after::decode(&mut cur, &mut fields) {
                Ok(()) => None,
                Err(e @ Error::Unsupported { .. }) => Some(e),
                Err(e) => return Err(e),
            };
            let through = fields.iter().map(|f| f.range.end).max().unwrap_or(cur.pos);
            if through < end {
                fields.push(Field::opaque(
                    "Other settings",
                    "model.after_telemetry",
                    through..end,
                ));
            }
            model.sensors = sensors;
            issue.map(|e| (e, through..end))
        }
        Err(e @ Error::Unsupported { .. }) => {
            // Incomplete record coverage cannot certify any slot or cross-record key conflicts.
            fields.retain(|f| f.section != "Telemetry");
            cur.records
                .retain(|record| !record.path.starts_with("telemetry.sensors["));
            for f in &mut fields {
                f.editable = false;
            }
            let through = fields.iter().map(|f| f.range.end).max().unwrap_or(16);
            if through < end {
                fields.push(Field::opaque(
                    "Other settings",
                    "model.unverified",
                    through..end,
                ));
            }
            Some((e, through..end))
        }
        Err(e) => return Err(e),
    };
    if let Some((issue, bytes)) = incomplete {
        model.warnings.push(issue.to_string());
        if let Error::Unsupported {
            path,
            offset,
            reason,
        } = issue
        {
            model.unverified = Some(super::UnverifiedRegion {
                path,
                reason,
                offset,
                bytes,
            });
        }
    }
    let runtime = u32::from_le_bytes(model.bytes[end..end + 4].try_into().unwrap());
    fields.push(Field::number(
        "Model",
        "model.runtime",
        end..end + 4,
        runtime,
    ));
    model.references = cur.references;
    model.records = cur.records;
    model.fields.extend(fields);
    Ok(())
}
