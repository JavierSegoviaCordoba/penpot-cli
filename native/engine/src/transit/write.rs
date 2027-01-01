// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes values as transit. From `com.cognitect.transit.impl.writer`.

use super::write_cache::WriteCache;
use super::{OBJECTS_MAP, cache};
use crate::cljs::{Keyword, js};
use crate::value::{Map, Matrix, Point, Rect, Value};

/// A value as `encode-str` writes it.
pub fn write(value: &Value) -> Result<String, String> {
    let mut out = Vec::new();
    write_to(value, &mut out)?;
    String::from_utf8(out).map_err(|error| error.to_string())
}

/// The same to a file, that is never whole in memory.
pub fn write_to(value: &Value, sink: &mut dyn std::io::Write) -> Result<(), String> {
    let mut writer = Writer {
        out: String::new(),
        cache: WriteCache::default(),
        sink: Some(sink),
    };
    if is_single(value) {
        writer.tag("'", |w| w.value(value))?;
    } else {
        writer.value(value)?;
    }
    writer.flush(0)
}

/// A value of only one text or number, that needs a quote when it is the whole document.
fn is_single(value: &Value) -> bool {
    match value {
        Value::Nil | Value::Bool(_) | Value::Number(_) | Value::Text(_) | Value::Keyword(_) | Value::Uuid(_) | Value::Date(_) => true,
        Value::Tagged(tagged) => tagged.0.chars().count() == 1,
        _ => false,
    }
}

/// What is written waits here until there is this much of it.
const WAITING: usize = 1 << 16;

struct Writer<'a> {
    out: String,
    cache: WriteCache,
    sink: Option<&'a mut dyn std::io::Write>,
}

type Written = Result<(), String>;

impl Writer<'_> {
    fn flush(&mut self, waiting: usize) -> Written {
        if self.out.len() > waiting
            && let Some(sink) = &mut self.sink
        {
            sink.write_all(self.out.as_bytes()).map_err(|error| error.to_string())?;
            self.out.clear();
        }
        Ok(())
    }

    fn value(&mut self, value: &Value) -> Written {
        match value {
            Value::Nil => self.out.push_str("null"),
            Value::Bool(value) => self.out.push_str(if *value { "true" } else { "false" }),
            Value::Number(number) if number.is_finite() => js::write_number(*number, &mut self.out),
            Value::Vector(items) => self.array(items)?,
            Value::List(items) => self.tag("list", |w| w.array(items))?,
            Value::Set(items) => self.tag("set", |w| w.array(items))?,
            Value::Map(map) => self.map(map)?,
            Value::Point(point) => self.record("point", &Point::KEYS, &point.numbers())?,
            Value::Matrix(matrix) => self.record("matrix", &Matrix::KEYS, &matrix.numbers())?,
            Value::Rect(rect) => self.record("rect", &Rect::KEYS, &rect.numbers())?,
            Value::Shape(shape) => self.tag("shape", |w| w.keyed(shape.attributes().iter().map(|(key, value)| (*key, value))))?,
            Value::Fills(fills) => self.tag("penpot/fills", |w| w.value(&fills.to_plain()))?,
            Value::Path(bytes) => self.tag("penpot/path-data", |w| {
                w.text(&format!("~b{}", super::base64::encode(bytes)), false);
                Ok(())
            })?,
            Value::Tagged(tagged) if &*tagged.0 == OBJECTS_MAP => self.tag(OBJECTS_MAP, |w| w.layers(&tagged.1))?,
            Value::Tagged(tagged) if !is_single(value) => self.tag(&tagged.0, |w| w.value(&tagged.1))?,
            single => self.single(single, false)?,
        }
        self.flush(WAITING)
    }

    /// What is written as one text.
    fn single(&mut self, value: &Value, as_key: bool) -> Written {
        let text = match value {
            Value::Nil => "~_".to_owned(),
            Value::Bool(value) => if *value { "~?t" } else { "~?f" }.to_owned(),
            Value::Number(number) => number_text(*number),
            Value::Text(text) if text.starts_with(['~', '^', '`']) => format!("~{text}"),
            Value::Text(text) => {
                self.text(text, as_key);
                return Ok(());
            }
            Value::Keyword(keyword) => format!("~:{}", keyword.name()),
            Value::Uuid(id) => format!("~u{id}"),
            Value::Date(ms) => format!("~m{ms}"),
            Value::Tagged(tagged) => match &tagged.1 {
                Value::Text(text) if is_single(value) => format!("~{}{text}", tagged.0),
                _ => return Err(format!("{} cannot be written as a text", tagged.0)),
            },
            _ => return Err("this value cannot be written as a text".into()),
        };
        self.text(&text, as_key);
        Ok(())
    }

    fn text(&mut self, text: &str, as_key: bool) {
        self.out.push('"');
        match cache::is_cacheable(text, as_key).then(|| self.cache.place(text)).flatten() {
            Some(place) => cache::code(place, &mut self.out),
            None => escape(text, &mut self.out),
        }
        self.out.push('"');
    }

    fn array(&mut self, items: &[Value]) -> Written {
        self.out.push('[');
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                self.out.push(',');
            }
            self.value(item)?;
        }
        self.out.push(']');
        Ok(())
    }

    fn map(&mut self, map: &Map) -> Written {
        if map.iter().all(|(key, _)| is_single(key)) {
            self.out.push_str("[\"^ \"");
            for (key, value) in map.iter() {
                self.out.push(',');
                self.single(key, true)?;
                self.out.push(',');
                self.value(value)?;
            }
            self.out.push(']');
            return Ok(());
        }
        let flat: Vec<Value> = map.iter().flat_map(|(key, value)| [key.clone(), value.clone()]).collect();
        self.tag("cmap", |w| w.array(&flat))
    }

    /// Each layer is a text, with transit of its own inside.
    fn layers(&mut self, layers: &Value) -> Written {
        let map = layers.as_map().ok_or("the layers of a page are not a map")?;
        self.out.push_str("[\"^ \"");
        for (key, value) in map.iter() {
            self.out.push(',');
            self.single(key, true)?;
            self.out.push_str(",\"");
            escape(&write(value)?, &mut self.out);
            self.out.push('"');
            self.flush(WAITING)?;
        }
        self.out.push(']');
        Ok(())
    }

    fn keyed<'a>(&mut self, entries: impl Iterator<Item = (Keyword, &'a Value)>) -> Written {
        self.out.push_str("[\"^ \"");
        for (key, value) in entries {
            self.out.push(',');
            self.single(&Value::Keyword(key), true)?;
            self.out.push(',');
            self.value(value)?;
        }
        self.out.push(']');
        Ok(())
    }

    fn record(&mut self, tag: &str, keys: &[Keyword], numbers: &[f64]) -> Written {
        let values: Vec<Value> = numbers.iter().map(|number| Value::Number(*number)).collect();
        self.tag(tag, |w| w.keyed(keys.iter().copied().zip(&values)))
    }

    fn tag(&mut self, tag: &str, content: impl FnOnce(&mut Self) -> Written) -> Written {
        self.out.push('[');
        self.text(&format!("~#{tag}"), true);
        self.out.push(',');
        content(self)?;
        self.out.push(']');
        Ok(())
    }
}

/// A number that is a key, or that JSON has no way to write.
fn number_text(number: f64) -> String {
    if number.is_nan() {
        "~zNaN".into()
    } else if number.is_infinite() {
        if number > 0.0 { "~zINF" } else { "~z-INF" }.into()
    } else {
        let mut text = if number.fract() == 0.0 { "~i" } else { "~d" }.to_owned();
        js::write_number(number, &mut text);
        text
    }
}

/// `JSON.stringify` of a text, without its quotes.
fn escape(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.find(|c: char| c < ' ' || c == '"' || c == '\\') {
        out.push_str(&rest[..at]);
        match rest.as_bytes()[at] {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            other => out.push_str(&format!("\\u{other:04x}")),
        }
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
}
