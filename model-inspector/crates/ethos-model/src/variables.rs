use super::{legacy::Cursor, logic::input_label, prefix, Field, Result, Value};
use serde_json::{json, Value as Json};

const SECTION: &str = "Variables";
const FUNCTIONS: [&str; 9] = [
    "Assign",
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "Percent",
    "Min",
    "Max",
    "Repurpose",
];

fn number(c: &mut Cursor<'_>, f: &mut Vec<Field>, path: String) -> Result<Json> {
    let (r, v, s) = c.source()?;
    let json = if let Value::Integer(n) = v {
        json!(n)
    } else {
        serde_json::to_value(&v).expect("operand serializes")
    };
    f.push(Field::new(SECTION, path, r, v, s, false));
    Ok(json)
}
fn condition(c: &mut Cursor<'_>, f: &mut Vec<Field>, path: String) -> Result<Json> {
    let (r, v, s) = c.source()?;
    let label = input_label(&v);
    let json = match label.as_deref() {
        Some("None") => Json::Null,
        Some(s) => json!(s),
        None => serde_json::to_value(&v).expect("source serializes"),
    };
    f.push(Field::new(SECTION, path, r, v, label.unwrap_or(s), false));
    Ok(json)
}
fn aggregate(f: &mut Vec<Field>, path: String, range: std::ops::Range<usize>, rows: Vec<Json>) {
    let display = serde_json::to_string(&rows).expect("condition table serializes");
    f.push(Field::new(SECTION, path, range, Value::Array(rows), display, false).summary());
}
pub(crate) fn decode(c: &mut Cursor<'_>, f: &mut Vec<Field>) -> Result<()> {
    for i in 0..prefix::count(c, f, SECTION, "variables", 64)? {
        let root = format!("variables[{i}]");
        c.path = root.clone();
        let record_start = c.pos;
        prefix::expected(c, 0)?;
        prefix::label(c, f, SECTION, &format!("{root}.name"), true)?;
        prefix::label(c, f, SECTION, &format!("{root}.comment"), false)?;
        number(c, f, format!("{root}.default"))?;
        let rates = format!("{root}.rates");
        let start = c.pos;
        let n = prefix::count(c, f, SECTION, &rates, 9)?;
        let mut rows = Vec::new();
        for j in 0..n {
            c.path = format!("{rates}[{j}]");
            let test = condition(c, f, format!("{rates}[{j}].condition"))?;
            let v = number(c, f, format!("{rates}[{j}].value"))?;
            rows.push(json!({"condition":test,"value":v}));
        }
        aggregate(f, rates, start..c.pos, rows);
        number(c, f, format!("{root}.minimum"))?;
        number(c, f, format!("{root}.maximum"))?;
        let actions = format!("{root}.actions");
        let start = c.pos;
        let n = prefix::count(c, f, SECTION, &actions, 10)?;
        let mut rows = Vec::new();
        for j in 0..n {
            let row = format!("{actions}[{j}]");
            c.path = row.clone();
            let test = condition(c, f, format!("{row}.condition"))?;
            let pos = c.pos;
            let op = c.byte()?;
            let label = FUNCTIONS
                .get(usize::from(op))
                .ok_or_else(|| c.unsupported(&format!("variable action {op}")))?;
            f.push(prefix::enumeration(
                SECTION,
                format!("{row}.function"),
                pos..c.pos,
                op.into(),
                Some(label),
            ));
            if op == 8 {
                let (r, v, display) = c.source()?;
                let actual_trims = f
                    .iter()
                    .find(|entry| entry.path == "trims.count")
                    .and_then(|entry| {
                        if let Value::Integer(count) = entry.typed {
                            Some(count)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                let target = if let Value::Source {
                    category: 14,
                    options: 0,
                    member,
                } = v
                {
                    (i64::from(member) < actual_trims).then(|| format!("Trim {member}"))
                } else {
                    None
                };
                f.push(Field::new(
                    SECTION,
                    format!("{row}.source"),
                    r,
                    v,
                    target.clone().unwrap_or(display),
                    false,
                ));
                let (r, v, display) = c.source()?;
                let step = if let Value::Integer(n) = v {
                    json!(n)
                } else {
                    serde_json::to_value(&v).expect("operand serializes")
                };
                f.push(Field::new(
                    SECTION,
                    format!("{row}.step"),
                    r,
                    v,
                    display,
                    false,
                ));
                let src = target
                    .map(|s| json!(s))
                    .unwrap_or_else(|| json!({"unverified_trim":true}));
                rows.push(json!({"condition":test,"function":label,"source":src,"step":step}));
            } else {
                let v = number(c, f, format!("{row}.source"))?;
                rows.push(json!({"condition":test,"function":label,"source":v}));
            }
        }
        aggregate(f, actions, start..c.pos, rows);
        c.record(root, record_start);
    }
    Ok(())
}
