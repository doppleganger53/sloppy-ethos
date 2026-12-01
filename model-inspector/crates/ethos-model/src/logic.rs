use super::{legacy::Cursor, prefix, Field, Result, Value};

const SWITCHES: &str = "Logic switches";

fn switch_name(id: u16) -> Option<String> {
    if id >= 42 {
        return None;
    }
    let letter = char::from(b'A' + (id / 3) as u8);
    let position = ["Up", "Middle", "Down"][usize::from(id % 3)];
    Some(format!("S{letter} {position}"))
}
pub(crate) fn input_label(value: &Value) -> Option<String> {
    match value {
        Value::Absent => Some("None".into()),
        Value::Source {
            category: 10,
            options: 0,
            member,
        } => switch_name(*member),
        Value::Source {
            category: 12,
            options: 0,
            member: 0,
        } => Some("FS1".into()),
        _ => None,
    }
}

pub(crate) fn switches(c: &mut Cursor<'_>, f: &mut Vec<Field>) -> Result<()> {
    for i in 0..prefix::count(c, f, SWITCHES, "logic_switches", 100)? {
        let root = format!("logic_switches[{i}]");
        c.path = root.clone();
        let at = c.pos;
        let key = c.byte()?;
        let label = match key {
            1 => "Around",
            2 => "Equal",
            3 => "Greater",
            4 => "Less",
            5 => "|a|>x",
            6 => "|a|<x",
            7 => "Delta",
            8 => "|Delta|",
            9 => "Range",
            10 => "AND",
            11 => "OR",
            12 => "XOR",
            13 => "Timer",
            14 => "Sticky",
            15 => "Edge",
            _ => return Err(c.unsupported(&format!("logic switch key {key}"))),
        };
        f.push(prefix::enumeration(
            SWITCHES,
            format!("{root}.key"),
            at..c.pos,
            key.into(),
            Some(label),
        ));
        prefix::expected(c, 1)?;
        for name in ["delay_on", "delay_off"] {
            let p = c.pos;
            let n = c.word()?;
            f.push(Field::new(
                SWITCHES,
                format!("{root}.{name}"),
                p..c.pos,
                Value::FixedPoint {
                    raw: n.into(),
                    scale: 10,
                },
                format!("{} s", f64::from(n) / 10.),
                false,
            ));
        }
        for name in ["min_duration", "max_duration"] {
            let p = c.pos;
            let n = c.word()?;
            f.push(Field::new(
                SWITCHES,
                format!("{root}.{name}"),
                p..c.pos,
                Value::FixedPoint {
                    raw: n.into(),
                    scale: 10,
                },
                format!("{} s", f64::from(n) / 10.),
                false,
            ));
        }
        let table_start = c.pos;
        let n = prefix::count(
            c,
            f,
            SWITCHES,
            &format!("{root}.values"),
            if matches!(key, 10..=12) { 9 } else { 64 },
        )?;
        if matches!(key, 10..=12) && n < 2 {
            return Err(c.unsupported("Boolean switch requires at least two inputs"));
        }
        let mut labels = Vec::new();
        for j in 0..n {
            let path = format!("{root}.values[{j}]");
            let (r, v, s) = c.source()?;
            let plain = Field::new(SWITCHES, path.clone(), r.clone(), v.clone(), s, false);
            let cell = match key {
                10..=12 => {
                    if let Some(label) = input_label(&v) {
                        Field::new(SWITCHES, path, r, v, label, false)
                    } else {
                        plain
                    }
                }
                13 if j < 2 => {
                    if let Value::Integer(raw) = v {
                        Field::new(
                            SWITCHES,
                            path,
                            r,
                            Value::FixedPoint { raw, scale: 10 },
                            format!("{} s", raw as f64 / 10.),
                            false,
                        )
                    } else {
                        plain
                    }
                }
                _ => plain,
            };
            if matches!(key, 10..=12) {
                let v = input_label(&cell.typed);
                labels.push(match v.as_deref() {
                    Some("None") => serde_json::Value::Null,
                    Some(value) => serde_json::json!(value),
                    None => serde_json::to_value(&cell.typed).expect("input serializes"),
                });
            }
            f.push(cell);
        }
        if matches!(key, 10..=12) {
            let display = serde_json::to_string(&labels).expect("input table serializes");
            f.push(
                Field::new(
                    SWITCHES,
                    format!("{root}.values"),
                    table_start..c.pos,
                    Value::Array(labels),
                    display,
                    false,
                )
                .summary(),
            );
        }
        prefix::source(c, f, SWITCHES, &format!("{root}.active_condition"))?;
        prefix::label(c, f, SWITCHES, &format!("{root}.name"), true)?;
        prefix::on_off(c, f, SWITCHES, &format!("{root}.negative"))?;
        if matches!(key, 7 | 8) {
            let p = c.pos;
            let n = c.byte()?;
            f.push(Field::new(
                SWITCHES,
                format!("{root}.check_interval"),
                p..c.pos,
                Value::FixedPoint {
                    raw: n.into(),
                    scale: 10,
                },
                format!("{} s", f64::from(n) / 10.),
                false,
            ));
        }
        prefix::on_off(c, f, SWITCHES, &format!("{root}.confirm_on"))?;
        prefix::on_off(c, f, SWITCHES, &format!("{root}.confirm_off"))?;
        prefix::label(c, f, SWITCHES, &format!("{root}.comment"), false)?;
        c.record(root, at);
    }
    Ok(())
}
