use super::{check, err};
use crate::{Error, Format, Result};
use serde_json::{Map, Value};
use std::{fs, path::Path, sync::atomic::AtomicBool};
pub fn validate(value: &Value, depth: usize) -> Result<()> {
    if depth > 64 {
        return Err(Error::Limit("Structured data nesting 64".into()));
    }
    match value {
        Value::Object(m) => {
            for v in m.values() {
                validate(v, depth + 1)?;
            }
        }
        Value::Array(a) => {
            for v in a {
                validate(v, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn toml_json(value: toml::Value) -> Result<Value> {
    Ok(match value {
        toml::Value::Datetime(v) => Value::String(v.to_string()),
        toml::Value::Table(t) => Value::Object(
            t.into_iter()
                .map(|(k, v)| Ok((k, toml_json(v)?)))
                .collect::<Result<_>>()?,
        ),
        toml::Value::Array(a) => Value::Array(a.into_iter().map(toml_json).collect::<Result<_>>()?),
        v => serde_json::to_value(v).map_err(err)?,
    })
}
fn json_toml(v: &Value) -> Result<toml::Value> {
    Ok(match v {
        Value::Object(m) => toml::Value::Table(
            m.iter()
                .map(|(k, v)| Ok((k.clone(), json_toml(v)?)))
                .collect::<Result<_>>()?,
        ),
        Value::Array(a) => toml::Value::Array(a.iter().map(json_toml).collect::<Result<_>>()?),
        Value::String(s) => toml::Value::String(s.clone()),
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                toml::Value::Integer(i)
            } else if n.to_string().contains(['.', 'e', 'E']) {
                toml::Value::Float(
                    n.as_f64()
                        .filter(|f| f.is_finite())
                        .ok_or_else(|| Error::Unsupported("TOML finite float".into()))?,
                )
            } else {
                return Err(Error::Unsupported("TOML integers must fit i64".into()));
            }
        }
        Value::Null => return Err(Error::Unsupported("TOML null".into())),
    })
}
pub fn load(path: &Path, format: Format, cancel: &AtomicBool) -> Result<Value> {
    check(cancel)?;
    if fs::metadata(path)?.len() > 64 * 1024 * 1024 {
        return Err(Error::Limit("Structured input 64 MiB".into()));
    }
    let text = fs::read_to_string(path)?;
    let text = text.trim_start_matches('\u{feff}');
    let value = match format {
        Format::Json => serde_json::from_str(text).map_err(err)?,
        Format::Yaml => serde_yaml_ng::from_str(text).map_err(err)?,
        Format::Toml => toml_json(toml::from_str(text).map_err(err)?)?,
        Format::Xml => xml(text, cancel)?,
        _ => return Err(Error::Unsupported("Structured input format".into())),
    };
    validate(&value, 0)?;
    Ok(value)
}
pub fn save(value: &Value, path: &Path, format: Format) -> Result<()> {
    let bytes = match format {
        Format::Json => serde_json::to_vec_pretty(value).map_err(err)?,
        Format::Yaml => serde_yaml_ng::to_string(value).map_err(err)?.into_bytes(),
        Format::Toml => {
            fn representable(v: &Value) -> bool {
                match v {
                    Value::Null => false,
                    Value::Object(m) => m.values().all(representable),
                    Value::Array(a) => a.iter().all(representable),
                    Value::Number(n) => n.as_u64().is_none_or(|n| n <= i64::MAX as u64),
                    _ => true,
                }
            }
            if !value.is_object() || !representable(value) {
                return Err(Error::Unsupported("TOML needs an object root; null/unsigned integers above i64 cannot be represented".into()));
            }
            toml::to_string_pretty(&json_toml(value)?)
                .map_err(|e| Error::Unsupported(e.to_string()))?
                .into_bytes()
        }
        _ => return Err(Error::Unsupported("Structured output".into())),
    };
    fs::write(path, bytes)?;
    Ok(())
}
fn insert(map: &mut Map<String, Value>, key: String, value: Value) {
    use serde_json::map::Entry;
    match map.entry(key) {
        Entry::Vacant(e) => {
            e.insert(value);
        }
        Entry::Occupied(mut e) => {
            if let Value::Array(a) = e.get_mut() {
                a.push(value);
            } else {
                let old = e.insert(Value::Null);
                e.insert(Value::Array(vec![old, value]));
            }
        }
    }
}
fn xml(text: &str, cancel: &AtomicBool) -> Result<Value> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    let mut stack: Vec<(String, Map<String, Value>)> = Vec::new();
    let mut root = Map::new();
    let mut nodes = 0;
    loop {
        check(cancel)?;
        let event = reader.read_event().map_err(err)?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                nodes += 1;
                if nodes > 100000 || stack.len() >= 64 {
                    return Err(Error::Limit("XML nodes/depth".into()));
                }
                let name = e.name().as_ref().to_owned();
                let mut map = Map::new();
                for a in e.attributes() {
                    let a = a.map_err(err)?;
                    map.insert(
                        format!("@{}", a.key.as_ref()),
                        Value::String(
                            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_err(err)?
                                .into_owned(),
                        ),
                    );
                }
                if empty {
                    if let Some((_, parent)) = stack.last_mut() {
                        insert(parent, name, Value::Object(map));
                    } else {
                        insert(&mut root, name, Value::Object(map));
                    }
                } else {
                    stack.push((name, map));
                }
            }
            Event::Text(e) => {
                let decoded = e.xml_content(quick_xml::XmlVersion::Implicit1_0);
                let text = quick_xml::escape::unescape(&decoded).map_err(err)?;
                if let Some((_, map)) = stack.last_mut() {
                    let v = map
                        .entry("#text")
                        .or_insert_with(|| Value::String(String::new()));
                    if let Value::String(s) = v {
                        s.push_str(&text);
                    }
                } else if !text.trim().is_empty() {
                    return Err(Error::Input("XML text outside root".into()));
                }
            }
            Event::CData(e) => {
                if let Some((_, map)) = stack.last_mut() {
                    let text = e.into_inner().into_owned();
                    let v = map
                        .entry("#text")
                        .or_insert_with(|| Value::String(String::new()));
                    if let Value::String(s) = v {
                        s.push_str(&text);
                    }
                }
            }
            Event::End(_) => {
                let (name, mut map) = stack
                    .pop()
                    .ok_or_else(|| Error::Input("XML closing element".into()))?;
                if map.keys().any(|k| !k.starts_with('@') && k != "#text")
                    && map
                        .get("#text")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.trim().is_empty())
                {
                    map.remove("#text");
                }
                if let Some((_, parent)) = stack.last_mut() {
                    insert(parent, name, Value::Object(map));
                } else {
                    insert(&mut root, name, Value::Object(map));
                }
            }
            Event::GeneralRef(e) => {
                let text = quick_xml::escape::unescape(&format!("&{};", e.as_ref()))
                    .map_err(err)?
                    .into_owned();
                if let Some((_, map)) = stack.last_mut() {
                    let value = map
                        .entry("#text")
                        .or_insert_with(|| Value::String(String::new()));
                    if let Value::String(s) = value {
                        s.push_str(&text);
                    }
                }
            }
            Event::DocType(_) => {
                return Err(Error::Unsupported("XML DTD/entities rejected".into()));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() || root.len() != 1 {
        return Err(Error::Input("XML requires one complete root".into()));
    }
    Ok(Value::Object(root))
}

/// Compare decimal digits and powers of ten without rounding through f64.
fn decimal_parts(number: &serde_json::Number) -> Option<(bool, String, i64)> {
    let text = number.as_str();
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let negative = mantissa.starts_with('-');
    let unsigned = mantissa.trim_start_matches('-');
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some((false, String::new(), 0));
    }
    let coefficient = significant.trim_end_matches('0');
    let trailing = significant.len() - coefficient.len();
    let power = exponent
        .parse::<i64>()
        .ok()?
        .checked_sub(i64::try_from(fraction.len()).ok()?)?
        .checked_add(i64::try_from(trailing).ok()?)?;
    Some((negative, coefficient.to_owned(), power))
}

pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            x == y
                || decimal_parts(x)
                    .zip(decimal_parts(y))
                    .is_some_and(|(p, q)| p == q)
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_value(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| same_value(v, w)))
        }
        _ => a == b,
    }
}

/// YAML cannot retain arbitrary precision JSON integers as numeric scalars.
/// Store the exact decimal digits as a quoted string and report the type loss.
pub fn yaml_numbers(value: &mut Value) -> bool {
    match value {
        Value::Number(n)
            if n.as_i64().is_none()
                && n.as_u64().is_none()
                && !n.to_string().contains(['.', 'e', 'E']) =>
        {
            *value = Value::String(n.to_string());
            true
        }
        Value::Array(a) => {
            let mut changed = false;
            for v in a {
                changed |= yaml_numbers(v);
            }
            changed
        }
        Value::Object(m) => {
            let mut changed = false;
            for v in m.values_mut() {
                changed |= yaml_numbers(v);
            }
            changed
        }
        _ => false,
    }
}
