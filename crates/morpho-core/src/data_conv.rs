use crate::engines::EngineId;
use crate::error::MorphoError;
use crate::format::Format;
use serde_json::{Map, Number, Value};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub fn convert_data_sync(
    input: &Path,
    source: Format,
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    let raw = fs::read_to_string(input).map_err(|source_err| MorphoError::Io {
        path: input.display().to_string(),
        source: source_err,
    })?;
    let content = raw.trim_start_matches('\u{feff}');
    let value = parse_value(content, source)?;
    let output = serialize_value(&value, target)?;

    fs::write(staged_out, output.as_bytes()).map_err(|source_err| MorphoError::Io {
        path: staged_out.display().to_string(),
        source: source_err,
    })
}

fn parse_value(input: &str, format: Format) -> Result<Value, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    match format {
        Format::Json => serde_json::from_str::<Value>(input).map_err(|err| {
            MorphoError::ConversionFailed {
                engine,
                detail: format!("Geçersiz JSON: {err}"),
            }
        }),
        Format::Yaml => serde_yaml::from_str::<Value>(input).map_err(|err| {
            MorphoError::ConversionFailed {
                engine,
                detail: format!("Geçersiz YAML: {err}"),
            }
        }),
        Format::Toml => {
            let parsed: toml::Value =
                toml::from_str(input).map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("Geçersiz TOML: {err}"),
                })?;
            serde_json::to_value(parsed).map_err(|err| MorphoError::ConversionFailed {
                engine,
                detail: format!("TOML verisi dönüştürülemedi: {err}"),
            })
        }
        Format::Csv => parse_delimited_to_json(input, b',', "CSV"),
        Format::Tsv => parse_delimited_to_json(input, b'\t', "TSV"),
        Format::Xml => parse_xml_to_json(input),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen veri kaynak formatı: {}",
            format.label()
        ))),
    }
}

fn parse_delimited_to_json(
    input: &str,
    delimiter: u8,
    label: &str,
) -> Result<Value, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(true)
        .from_reader(input.as_bytes());

    let headers: Vec<String> = reader
        .headers()
        .map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("{label} başlık satırı okunamadı: {err}"),
        })?
        .iter()
        .map(ToOwned::to_owned)
        .collect();

    let mut rows = Vec::new();
    for record_res in reader.records() {
        let record = record_res.map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("{label} satırı okunamadı: {err}"),
        })?;
        let mut obj = Map::new();
        for (idx, header) in headers.iter().enumerate() {
            let cell = record.get(idx).unwrap_or("");
            obj.insert(header.clone(), coerce_csv_cell(cell));
        }
        rows.push(Value::Object(obj));
    }

    Ok(Value::Array(rows))
}

fn coerce_csv_cell(cell: &str) -> Value {
    let trimmed = cell.trim();
    if trimmed.is_empty() {
        return Value::String(String::new());
    }
    if trimmed.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    let digits = trimmed.strip_prefix('-').unwrap_or(trimmed);
    let has_leading_zero_int =
        digits.len() > 1 && digits.starts_with('0') && !digits.starts_with("0.");
    if !has_leading_zero_int {
        if let Ok(int_val) = trimmed.parse::<i64>() {
            return Value::Number(Number::from(int_val));
        }
        if let Ok(float_val) = trimmed.parse::<f64>() {
            if let Some(num) = Number::from_f64(float_val) {
                return Value::Number(num);
            }
        }
    }
    Value::String(cell.to_string())
}

fn serialize_value(value: &Value, target: Format) -> Result<String, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    match target {
        Format::Json => {
            let mut out = serde_json::to_string_pretty(value).map_err(|err| {
                MorphoError::ConversionFailed {
                    engine,
                    detail: format!("JSON yazılamadı: {err}"),
                }
            })?;
            out.push('\n');
            Ok(out)
        }
        Format::Yaml => serde_yaml::to_string(value).map_err(|err| {
            MorphoError::ConversionFailed {
                engine,
                detail: format!("YAML yazılamadı: {err}"),
            }
        }),
        Format::Toml => {
            let wrapped = wrap_for_toml_root(strip_nulls(value));
            toml::to_string_pretty(&wrapped).map_err(|err| MorphoError::ConversionFailed {
                engine,
                detail: format!("TOML yazılamadı: {err}"),
            })
        }
        Format::Csv => serialize_to_delimited(value, b',', "CSV"),
        Format::Tsv => serialize_to_delimited(value, b'\t', "TSV"),
        Format::Xml => serialize_to_xml(value),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen veri hedef formatı: {}",
            target.label()
        ))),
    }
}

fn strip_nulls(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let cleaned: Map<String, Value> = map
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), strip_nulls(v)))
                .collect();
            Value::Object(cleaned)
        }
        Value::Array(arr) => {
            Value::Array(arr.iter().filter(|v| !v.is_null()).map(strip_nulls).collect())
        }
        other => other.clone(),
    }
}

fn wrap_for_toml_root(value: Value) -> Value {
    match value {
        Value::Object(_) => value,
        Value::Array(_) => {
            let mut map = Map::new();
            map.insert("items".to_string(), value);
            Value::Object(map)
        }
        scalar => {
            let mut map = Map::new();
            map.insert("value".to_string(), scalar);
            Value::Object(map)
        }
    }
}

fn serialize_to_delimited(
    value: &Value,
    delimiter: u8,
    label: &str,
) -> Result<String, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();

    let rows: Vec<&Map<String, Value>> = match value {
        Value::Array(arr) => arr
            .iter()
            .map(|item| {
                item.as_object().ok_or_else(|| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("{label} çıktısı için dizideki tüm öğeler nesne (satır) olmalıdır"),
                })
            })
            .collect::<Result<Vec<_>, _>>()?,
        Value::Object(map) => {
            // Allow round-tripping TOML/XML wrappers such as { items = [...] } or { root = { item = [...] } }
            if map.len() == 1 {
                if let Some(Value::Array(arr)) = map.values().next() {
                    arr.iter()
                        .map(|item| {
                            item.as_object().ok_or_else(|| MorphoError::ConversionFailed {
                                engine: engine.clone(),
                                detail: format!("{label} çıktısı için liste öğeleri nesne olmalıdır"),
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?
                } else {
                    vec![map]
                }
            } else {
                vec![map]
            }
        }
        _ => {
            return Err(MorphoError::ConversionFailed {
                engine,
                detail: format!("Bu veri tablo/nesne yapısında olmadığı için {label} formatına çevrilemez"),
            });
        }
    };

    if rows.is_empty() {
        return Err(MorphoError::ConversionFailed {
            engine,
            detail: format!("Boş veri {label} formatına dönüştürülemez"),
        });
    }

    let mut headers = Vec::new();
    let mut seen = HashSet::new();
    for row in &rows {
        for key in row.keys() {
            if seen.insert(key.clone()) {
                headers.push(key.clone());
            }
        }
    }

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(Vec::new());
    wtr.write_record(&headers)
        .map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("{label} başlığı yazılamadı: {err}"),
        })?;

    for row in rows {
        let fields: Vec<String> = headers
            .iter()
            .map(|h| match row.get(h) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => b.to_string(),
                Some(Value::Number(n)) => n.to_string(),
                Some(nested) => serde_json::to_string(nested).unwrap_or_default(),
            })
            .collect();
        wtr.write_record(&fields)
            .map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("{label} satırı yazılamadı: {err}"),
            })?;
    }

    let bytes = wtr.into_inner().map_err(|err| MorphoError::ConversionFailed {
        engine: engine.clone(),
        detail: format!("{label} çıktısı tamamlanamadı: {err}"),
    })?;

    String::from_utf8(bytes).map_err(|err| MorphoError::ConversionFailed {
        engine,
        detail: format!("{label} UTF-8 hatası: {err}"),
    })
}

// --- Pure-Rust XML <-> JSON parser & serializer (zero extra dependencies) ---

struct XmlParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> XmlParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn consume_str(&mut self, needle: &str) -> bool {
        if self.rest().starts_with(needle) {
            self.pos += needle.len();
            true
        } else {
            false
        }
    }

    fn err(&self, msg: impl Into<String>) -> MorphoError {
        MorphoError::ConversionFailed {
            engine: EngineId::NativeRust.display_name().to_string(),
            detail: format!("Geçersiz XML: {}", msg.into()),
        }
    }

    fn skip_prolog_misc(&mut self) -> Result<(), MorphoError> {
        loop {
            self.skip_ws();
            if self.consume_str("<!--") {
                let Some(idx) = self.rest().find("-->") else {
                    return Err(self.err("Kapatılmamış XML yorumu"));
                };
                self.pos += idx + 3;
            } else if self.consume_str("<?") {
                let Some(idx) = self.rest().find("?>") else {
                    return Err(self.err("Kapatılmamış XML bildirim etiketi"));
                };
                self.pos += idx + 2;
            } else if self.consume_str("<!DOCTYPE") || self.consume_str("<!doctype") {
                self.skip_doctype()?;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn skip_doctype(&mut self) -> Result<(), MorphoError> {
        let mut depth = 1usize;
        let mut in_bracket = false;
        while let Some(ch) = self.rest().chars().next() {
            self.pos += ch.len_utf8();
            match ch {
                '[' => in_bracket = true,
                ']' => in_bracket = false,
                '<' if !in_bracket => depth += 1,
                '>' if !in_bracket => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        Err(self.err("Kapatılmamış DOCTYPE tanımı"))
    }

    fn read_name(&mut self) -> Result<String, MorphoError> {
        let start = self.pos;
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(self.err("Beklenen etiket veya öznitelik adı bulunamadı"));
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn read_attr_value(&mut self) -> Result<String, MorphoError> {
        self.skip_ws();
        let quote = match self.rest().chars().next() {
            Some(q @ ('"' | '\'')) => {
                self.pos += 1;
                q
            }
            _ => return Err(self.err("Öznitelik değeri tırnak içinde olmalıdır")),
        };
        let start = self.pos;
        let Some(end_rel) = self.rest().find(quote) else {
            return Err(self.err("Kapatılmamış öznitelik tırnağı"));
        };
        let raw = &self.src[start..start + end_rel];
        self.pos += end_rel + 1;
        Ok(unescape_xml(raw))
    }

    fn parse_element(&mut self) -> Result<(String, Value), MorphoError> {
        if !self.consume_str("<") {
            return Err(self.err("'<' bekleniyordu"));
        }
        let tag = self.read_name()?;
        let mut map = Map::new();
        let mut has_attrs = false;
        let mut has_children = false;
        let mut text_buf = String::new();

        loop {
            self.skip_ws();
            if self.consume_str("/>") {
                return Ok((
                    tag,
                    if has_attrs {
                        Value::Object(map)
                    } else {
                        Value::String(String::new())
                    },
                ));
            }
            if self.consume_str(">") {
                break;
            }
            let attr_name = self.read_name()?;
            self.skip_ws();
            if !self.consume_str("=") {
                return Err(self.err(format!("'{attr_name}' özniteliğinden sonra '=' bekleniyordu")));
            }
            let attr_val = self.read_attr_value()?;
            has_attrs = true;
            map.insert(format!("@{attr_name}"), Value::String(attr_val));
        }

        loop {
            if self.is_eof() {
                return Err(self.err(format!("Kapatılmamış <{tag}> etiketi")));
            }
            if self.rest().starts_with("</") {
                self.pos += 2;
                let close_tag = self.read_name()?;
                self.skip_ws();
                if !self.consume_str(">") {
                    return Err(self.err(format!("</{close_tag}> kapanışında '>' bekleniyordu")));
                }
                if close_tag != tag {
                    return Err(self.err(format!(
                        "Eşleşmeyen etiket: <{tag}> yerine </{close_tag}> bulundu"
                    )));
                }
                break;
            }
            if self.consume_str("<!--") {
                let Some(idx) = self.rest().find("-->") else {
                    return Err(self.err("Kapatılmamış XML yorumu"));
                };
                self.pos += idx + 3;
                continue;
            }
            if self.consume_str("<![CDATA[") {
                let Some(idx) = self.rest().find("]]>") else {
                    return Err(self.err("Kapatılmamış CDATA bloğu"));
                };
                text_buf.push_str(&self.rest()[..idx]);
                self.pos += idx + 3;
                continue;
            }
            if self.consume_str("<?") {
                let Some(idx) = self.rest().find("?>") else {
                    return Err(self.err("Kapatılmamış XML işlem yönergesi"));
                };
                self.pos += idx + 2;
                continue;
            }
            if self.rest().starts_with('<') {
                let (child_name, child_val) = self.parse_element()?;
                has_children = true;
                match map.get_mut(&child_name) {
                    Some(Value::Array(arr)) => arr.push(child_val),
                    Some(existing) => {
                        let prev = std::mem::replace(existing, Value::Null);
                        *existing = Value::Array(vec![prev, child_val]);
                    }
                    None => {
                        map.insert(child_name, child_val);
                    }
                }
                continue;
            }

            let next_lt = self.rest().find('<').unwrap_or(self.rest().len());
            let chunk = &self.rest()[..next_lt];
            text_buf.push_str(&unescape_xml(chunk));
            self.pos += next_lt;
        }

        let trimmed_text = text_buf.trim();
        let value = if has_children || has_attrs {
            if !trimmed_text.is_empty() {
                map.insert("#text".to_string(), coerce_csv_cell(trimmed_text));
            }
            Value::Object(map)
        } else {
            coerce_csv_cell(trimmed_text)
        };

        Ok((tag, value))
    }
}

fn unescape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn escape_xml_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_xml_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_xml_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for (idx, ch) in raw.chars().enumerate() {
        let valid = if idx == 0 {
            ch.is_alphabetic() || ch == '_'
        } else {
            ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':')
        };
        if valid {
            out.push(ch);
        } else if idx == 0 {
            out.push('_');
            if ch.is_alphanumeric() {
                out.push(ch);
            }
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

fn parse_xml_to_json(input: &str) -> Result<Value, MorphoError> {
    let mut parser = XmlParser::new(input);
    parser.skip_prolog_misc()?;
    let (root_tag, root_val) = parser.parse_element()?;
    let mut wrapper = Map::new();
    wrapper.insert(root_tag, root_val);
    Ok(Value::Object(wrapper))
}

fn serialize_to_xml(value: &Value) -> Result<String, MorphoError> {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    match value {
        Value::Object(map) if map.len() == 1 => {
            let (key, inner) = map.iter().next().expect("len == 1");
            if matches!(inner, Value::Array(_)) {
                write_xml_node(&mut out, "root", value, 0);
            } else {
                write_xml_node(&mut out, key, inner, 0);
            }
        }
        _ => {
            write_xml_node(&mut out, "root", value, 0);
        }
    }
    Ok(out)
}

fn write_xml_node(out: &mut String, raw_tag: &str, value: &Value, depth: usize) {
    let tag = sanitize_xml_name(raw_tag);
    let indent = "  ".repeat(depth);

    match value {
        Value::Array(arr) => {
            for item in arr {
                let child_tag = if matches!(item, Value::Array(_)) {
                    "item"
                } else {
                    raw_tag
                };
                write_xml_node(out, child_tag, item, depth);
            }
        }
        Value::Object(map) => {
            let mut attrs = Vec::new();
            let mut children = Vec::new();
            let mut text_node: Option<&Value> = None;

            for (k, v) in map {
                if let Some(attr_name) = k.strip_prefix('@') {
                    attrs.push((sanitize_xml_name(attr_name), value_to_scalar(v)));
                } else if k == "#text" {
                    text_node = Some(v);
                } else {
                    children.push((k, v));
                }
            }

            out.push_str(&indent);
            out.push('<');
            out.push_str(&tag);
            for (k, v) in &attrs {
                out.push(' ');
                out.push_str(k);
                out.push_str("=\"");
                out.push_str(&escape_xml_attr(v));
                out.push('"');
            }

            if children.is_empty() && text_node.is_none() {
                out.push_str("/>\n");
            } else if children.is_empty() {
                out.push('>');
                if let Some(t) = text_node {
                    out.push_str(&escape_xml_text(&value_to_scalar(t)));
                }
                out.push_str(&format!("</{tag}>\n"));
            } else {
                out.push_str(">\n");
                if let Some(t) = text_node {
                    out.push_str(&indent);
                    out.push_str("  ");
                    out.push_str(&escape_xml_text(&value_to_scalar(t)));
                    out.push('\n');
                }
                for (ck, cv) in children {
                    write_xml_node(out, ck, cv, depth + 1);
                }
                out.push_str(&indent);
                out.push_str(&format!("</{tag}>\n"));
            }
        }
        scalar => {
            out.push_str(&indent);
            let txt = value_to_scalar(scalar);
            if txt.is_empty() {
                out.push_str(&format!("<{tag}/>\n"));
            } else {
                out.push_str(&format!("<{tag}>{}</{tag}>\n", escape_xml_text(&txt)));
            }
        }
    }
}

fn value_to_scalar(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
