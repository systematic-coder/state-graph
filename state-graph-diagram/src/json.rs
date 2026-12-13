//! A tiny JSON writer for the diagram export: no serde, keys sorted, two-space indent.

use std::collections::BTreeMap;

pub(crate) enum Value {
    Str(String),
    Num(u64),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

impl Value {
    pub(crate) fn write(&self, out: &mut String, depth: usize) {
        match self {
            Value::Str(text) => {
                out.push('"');
                escape_into(text, out);
                out.push('"');
            }
            Value::Num(number) => out.push_str(&number.to_string()),
            Value::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, depth + 1);
                    item.write(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push(']');
            }
            Value::Obj(fields) => {
                if fields.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                for (index, (key, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, depth + 1);
                    out.push('"');
                    escape_into(key, out);
                    out.push_str("\": ");
                    value.write(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push('}');
            }
        }
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn escape_into(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Value;
    use std::collections::BTreeMap;

    #[test]
    fn escapes_quotes_backslashes_and_control_characters() {
        let mut out = String::new();
        Value::Str("a\"b\\c\nd".to_string()).write(&mut out, 0);
        assert_eq!(out, "\"a\\\"b\\\\c\\u000ad\"");
    }

    #[test]
    fn object_keys_come_out_sorted() {
        let mut fields = BTreeMap::new();
        fields.insert("zeta".to_string(), Value::Num(1));
        fields.insert("alpha".to_string(), Value::Num(2));
        let mut out = String::new();
        Value::Obj(fields).write(&mut out, 0);
        assert_eq!(out, "{\n  \"alpha\": 2,\n  \"zeta\": 1\n}");
    }
}
