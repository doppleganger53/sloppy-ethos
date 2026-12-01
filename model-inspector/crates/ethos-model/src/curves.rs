//! Point counts and grid mode are stored before the smoothing flag. The ordered
//! point data follows it. Each coordinate uses the firmware's packed operand encoding.
use super::{legacy::Cursor, prefix, Field, Result, Value};
use serde_json::{json, Value as Json};

const SECTION: &str = "Curves";
pub(crate) fn reference(c: &mut Cursor<'_>, fields: &mut Vec<Field>, path: &str) -> Result<()> {
    let start = c.pos;
    let selector = c.byte()?;
    let (value, display) = match selector {
        0 => (Value::Absent, "None".into()),
        1 => {
            let (range, value, display) = c.source()?;
            fields.push(Field::new(
                "Mixes",
                format!("{path}.exponent"),
                range,
                value,
                display.clone(),
                false,
            ));
            (
                Value::Enum {
                    raw: 1,
                    label: Some("Expo".into()),
                },
                format!("Expo {display}"),
            )
        }
        2..=51 => {
            c.curve_reference(start, selector);
            let slot = usize::from(selector - 2);
            (
                Value::Reference {
                    collection: "curves".into(),
                    slot,
                },
                format!("Curve slot {slot}"),
            )
        }
        _ => return Err(c.unsupported(&format!("curve selector {selector}"))),
    };
    fields.push(Field::new("Mixes", path, start..c.pos, value, display, false).projected());
    Ok(())
}

const FUNCTIONS: [&str; 7] = ["None", "x>0", "x<0", "|x|", "f>0", "f<0", "|f|"];

fn coordinate(c: &mut Cursor<'_>, fields: &mut Vec<Field>, path: &str, scale: i64) -> Result<Json> {
    let (range, v, display) = c.source()?;
    if let Value::Integer(raw) = v {
        let number = if raw % scale == 0 {
            json!(raw / scale)
        } else {
            json!(raw as f64 / scale as f64)
        };
        fields.push(Field::new(
            SECTION,
            path,
            range,
            Value::FixedPoint {
                raw,
                scale: scale as u32,
            },
            format!("{number}%"),
            false,
        ));
        Ok(number)
    } else {
        let value = serde_json::to_value(&v).expect("field values serialize");
        fields.push(Field::new(SECTION, path, range, v, display, false));
        Ok(value)
    }
}
fn integer_operand(c: &mut Cursor<'_>, f: &mut Vec<Field>, path: &str) -> Result<()> {
    let (range, v, display) = c.source()?;
    f.push(Field::new(SECTION, path, range, v, display, false));
    Ok(())
}

pub(crate) fn decode(
    c: &mut Cursor<'_>,
    f: &mut Vec<Field>,
    ranges: &mut Vec<std::ops::Range<usize>>,
) -> Result<()> {
    for i in 0..prefix::count(c, f, SECTION, "curves", 50)? {
        let start = c.pos;
        let root = format!("curves[{i}]");
        c.path = root.clone();
        prefix::expected(c, 0)?;
        prefix::label(c, f, SECTION, &format!("{root}.name"), true)?;
        let at = c.pos;
        let kind = c.byte()?;
        let label = match kind {
            0 => "None",
            1 => "Expo",
            2 => "Function",
            3 => "Custom",
            _ => return Err(c.unsupported(&format!("curve type {kind}"))),
        };
        f.push(prefix::enumeration(
            SECTION,
            format!("{root}.type"),
            at..c.pos,
            kind.into(),
            Some(label),
        ));
        if kind == 0 {
            ranges.push(start..c.pos);
            continue;
        }
        if kind == 1 {
            prefix::percent_source(c, f, SECTION, &format!("{root}.offset"))?;
        } else {
            coordinate(c, f, &format!("{root}.offset"), 10)?;
        }
        match kind {
            1 => {
                integer_operand(c, f, &format!("{root}.exponent"))?;
                integer_operand(c, f, &format!("{root}.weight"))?;
            }
            2 => {
                let p = c.pos;
                let n = c.byte()?;
                let label = FUNCTIONS.get(usize::from(n)).copied();
                f.push(prefix::enumeration(
                    SECTION,
                    format!("{root}.function"),
                    p..c.pos,
                    n.into(),
                    label,
                ));
            }
            3 => read_points(c, f, &root)?,
            _ => unreachable!(),
        }
        ranges.push(start..c.pos);
    }
    Ok(())
}

fn read_points(c: &mut Cursor<'_>, f: &mut Vec<Field>, root: &str) -> Result<()> {
    let points = format!("{root}.points");
    c.path = points.clone();
    let n = prefix::byte(c, f, SECTION, &format!("{points}.count"))?;
    if !(2..=21).contains(&n) {
        return Err(c.unsupported(&format!("point count {n} outside 2..21")));
    }
    let p = c.pos;
    let easy = c.byte()?;
    if easy > 1 {
        return Err(c.unsupported("curve grid mode"));
    }
    f.push(prefix::enumeration(
        SECTION,
        format!("{root}.easy_mode"),
        p..c.pos,
        easy.into(),
        Some(if easy == 1 { "On" } else { "Off" }),
    ));
    prefix::on_off(c, f, SECTION, &format!("{root}.smooth"))?;
    let start = c.pos;
    let mut points_json = Vec::with_capacity(n.into());
    for j in 0..n {
        let path = format!("{points}[{j}]");
        let x = if easy == 0 {
            Some(coordinate(c, f, &format!("{path}.x"), 1)?)
        } else {
            None
        };
        let y = coordinate(c, f, &format!("{path}.y"), 10)?;
        points_json.push(if let Some(x) = x {
            json!({"x":x,"y":y})
        } else {
            y
        });
    }
    let display = serde_json::to_string(&points_json).expect("point values serialize");
    f.push(
        Field::new(
            SECTION,
            points,
            start..c.pos,
            Value::Array(points_json),
            display,
            false,
        )
        .summary(),
    );
    Ok(())
}
