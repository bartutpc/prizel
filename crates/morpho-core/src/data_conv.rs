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
        Format::Csv => parse_csv_to_json(input),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen veri kaynak formatı: {}",
            format.label()
        ))),
    }
}

fn parse_csv_to_json(input: &str) -> Result<Value, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(input.as_bytes());

    let headers: Vec<String> = reader
        .headers()
        .map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("CSV başlık satırı okunamadı: {err}"),
        })?
        .iter()
        .map(ToOwned::to_owned)
        .collect();

    let mut rows = Vec::new();
    for record_res in reader.records() {
        let record = record_res.map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("CSV satırı okunamadı: {err}"),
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
        Format::Csv => serialize_to_csv(value),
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

fn serialize_to_csv(value: &Value) -> Result<String, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();

    let rows: Vec<&Map<String, Value>> = match value {
        Value::Array(arr) => arr
            .iter()
            .map(|item| {
                item.as_object().ok_or_else(|| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: "CSV çıktısı için dizideki tüm öğeler nesne (satır) olmalıdır"
                        .to_string(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?,
        Value::Object(map) => {
            // Allow round-tripping TOML files wrapped as { items = [...] }
            if map.len() == 1 {
                if let Some(Value::Array(arr)) = map.values().next() {
                    arr.iter()
                        .map(|item| {
                            item.as_object().ok_or_else(|| MorphoError::ConversionFailed {
                                engine: engine.clone(),
                                detail: "CSV çıktısı için liste öğeleri nesne olmalıdır"
                                    .to_string(),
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
                detail: "Bu veri tablo/nesne yapısında olmadığı için CSV formatına çevrilemez"
                    .to_string(),
            });
        }
    };

    if rows.is_empty() {
        return Err(MorphoError::ConversionFailed {
            engine,
            detail: "Boş veri CSV formatına dönüştürülemez".to_string(),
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

    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record(&headers)
        .map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("CSV başlığı yazılamadı: {err}"),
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
                detail: format!("CSV satırı yazılamadı: {err}"),
            })?;
    }

    let bytes = wtr.into_inner().map_err(|err| MorphoError::ConversionFailed {
        engine: engine.clone(),
        detail: format!("CSV çıktısı tamamlanamadı: {err}"),
    })?;

    String::from_utf8(bytes).map_err(|err| MorphoError::ConversionFailed {
        engine,
        detail: format!("CSV UTF-8 hatası: {err}"),
    })
}
