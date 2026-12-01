//! The legacy trainer block stores the role and link before the role-specific model settings.
use super::{legacy::Cursor, prefix, Field, Result, Value};

const SECTION: &str = "Trainer";
const LINKS: [&str; 4] = ["Cable", "Bluetooth", "External SBUS", "External CPPM"];

const ANALOGS: [&str; 11] = [
    "Rudder",
    "Elevator",
    "Throttle",
    "Aileron",
    "Pot1",
    "Pot2",
    "Ext1",
    "Ext2",
    "Pot3",
    "Slider left",
    "Slider right",
];
fn activation_name(v: &Value) -> Option<String> {
    match v {
        Value::Source {
            category: 1,
            options: 0,
            member: 0,
        } => Some("Always on".into()),
        Value::Source {
            category: 12,
            options: 0,
            member,
        } if *member < 6 => Some(format!("FS{}", member + 1)),
        _ => super::logic::input_label(v),
    }
}
fn trainer_source(
    c: &mut Cursor<'_>,
    f: &mut Vec<Field>,
    path: &str,
    activation: bool,
) -> Result<()> {
    let (r, v, display) = c.source()?;
    let label = if activation {
        activation_name(&v)
    } else {
        match v {
            Value::Absent => Some("None".into()),
            Value::Source {
                category: 8,
                options: 0,
                member,
            } => ANALOGS.get(usize::from(member)).map(|s| s.to_string()),
            _ => None,
        }
    };
    f.push(Field::new(
        SECTION,
        path,
        r,
        v,
        label.unwrap_or(display),
        false,
    ));
    Ok(())
}

pub(crate) fn decode(c: &mut Cursor<'_>, f: &mut Vec<Field>) -> Result<()> {
    c.path = "trainer.mode".into();
    let p = c.pos;
    let role = c.byte()?;
    let label = match role {
        0 => "Off",
        1 => "Master",
        2 => "Slave",
        _ => return Err(c.unsupported(&format!("trainer role {role}"))),
    };
    f.push(prefix::enumeration(
        SECTION,
        "trainer.mode",
        p..c.pos,
        role.into(),
        Some(label),
    ));
    c.path = "trainer.link".into();
    let p = c.pos;
    let link = c.byte()?;
    let name = LINKS
        .get(usize::from(link))
        .ok_or_else(|| c.unsupported(&format!("trainer link {link}")))?;
    f.push(prefix::enumeration(
        SECTION,
        "trainer.link",
        p..c.pos,
        link.into(),
        Some(name),
    ));
    match role {
        0 => {}
        1 => {
            trainer_source(c, f, "trainer.condition", true)?;
            for i in 0..16 {
                let row = format!("trainer.channels[{i}]");
                c.path = row.clone();
                let p = c.pos;
                let mode = c.byte()?;
                let kind = match mode {
                    0 => Some("Off"),
                    1 => Some("Add"),
                    2 => Some("Replace"),
                    _ => None,
                };
                f.push(prefix::enumeration(
                    SECTION,
                    format!("{row}.mode"),
                    p..c.pos,
                    mode.into(),
                    kind,
                ));
                let p = c.pos;
                let weight = c.byte()? as i8;
                f.push(Field::number(
                    SECTION,
                    format!("{row}.weight"),
                    p..c.pos,
                    weight,
                ));
                trainer_source(c, f, &format!("{row}.destination"), false)?;
                trainer_source(c, f, &format!("{row}.active_condition"), true)?;
            }
        }
        2 => {
            c.path = "trainer.channel_range".into();
            let p = c.pos;
            let origin = prefix::byte(c, f, SECTION, "trainer.channels_start")?;
            let n = prefix::byte(c, f, SECTION, "trainer.channels_count")?;
            let end = u16::from(origin) + u16::from(n);
            if n > 0 && end <= 64 {
                let display = format!("CH{}-CH{end}", u16::from(origin) + 1);
                f.push(
                    Field::new(
                        SECTION,
                        "trainer.channel_range",
                        p..c.pos,
                        Value::Text(display.clone()),
                        display,
                        false,
                    )
                    .summary(),
                );
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
