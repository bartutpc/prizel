use crate::engines::EngineId;
use crate::error::MorphoError;
use crate::format::Format;
use std::fs;
use std::path::Path;

pub fn convert_subtitle_sync(
    input: &Path,
    source: Format,
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    let raw = fs::read_to_string(input).map_err(|source_err| MorphoError::Io {
        path: input.display().to_string(),
        source: source_err,
    })?;
    let content = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");

    let converted = match (source, target) {
        (Format::Srt, Format::Vtt) => srt_to_vtt(&content),
        (Format::Vtt, Format::Srt) => vtt_to_srt(&content),
        _ => {
            return Err(MorphoError::InvalidInput(format!(
                "Desteklenmeyen altyazı dönüşümü: {} → {}",
                source.label(),
                target.label()
            )));
        }
    };

    if converted.trim().is_empty() {
        return Err(MorphoError::EmptyOutput {
            engine: EngineId::NativeRust.display_name().to_string(),
        });
    }

    fs::write(staged_out, converted.as_bytes()).map_err(|source_err| MorphoError::Io {
        path: staged_out.display().to_string(),
        source: source_err,
    })
}

fn srt_to_vtt(input: &str) -> String {
    let mut out = String::from("WEBVTT\n\n");
    let blocks: Vec<&str> = input.split("\n\n").collect();
    let mut cue_count = 0usize;

    for raw_block in blocks {
        let lines: Vec<&str> = raw_block
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }

        let Some(time_idx) = lines.iter().position(|line| line.contains("-->")) else {
            continue;
        };

        let Some((start_raw, rest)) = lines[time_idx].split_once("-->") else {
            continue;
        };
        let start = normalize_timestamp(start_raw.trim(), '.');
        let mut rest_parts = rest.split_whitespace();
        let Some(end_raw) = rest_parts.next() else {
            continue;
        };
        let end = normalize_timestamp(end_raw, '.');
        let settings: Vec<&str> = rest_parts.collect();

        if cue_count > 0 {
            out.push('\n');
        }
        cue_count += 1;

        if settings.is_empty() {
            out.push_str(&format!("{start} --> {end}\n"));
        } else {
            out.push_str(&format!("{start} --> {end} {}\n", settings.join(" ")));
        }

        for text_line in &lines[time_idx + 1..] {
            out.push_str(text_line);
            out.push('\n');
        }
    }

    out
}

fn vtt_to_srt(input: &str) -> String {
    let mut out = String::new();
    let blocks: Vec<&str> = input.split("\n\n").collect();
    let mut cue_index = 0usize;

    for raw_block in blocks {
        let lines: Vec<&str> = raw_block
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }

        let first = lines[0].trim();
        if first.starts_with("WEBVTT")
            || first.starts_with("NOTE")
            || first.starts_with("STYLE")
            || first.starts_with("REGION")
        {
            continue;
        }

        let Some(time_idx) = lines.iter().position(|line| line.contains("-->")) else {
            continue;
        };
        let Some((start_raw, rest)) = lines[time_idx].split_once("-->") else {
            continue;
        };
        let start = normalize_timestamp(start_raw.trim(), ',');
        let Some(end_raw) = rest.split_whitespace().next() else {
            continue;
        };
        let end = normalize_timestamp(end_raw, ',');

        if cue_index > 0 {
            out.push('\n');
        }
        cue_index += 1;
        out.push_str(&format!("{cue_index}\n{start} --> {end}\n"));
        for text_line in &lines[time_idx + 1..] {
            out.push_str(text_line);
            out.push('\n');
        }
    }

    out
}

/// Normalizes `MM:SS.mmm` or `HH:MM:SS,mmm` timestamps into `HH:MM:SS{sep}mmm`.
fn normalize_timestamp(raw: &str, sep: char) -> String {
    let unified = raw.replace(',', ".");
    let (hms, ms) = match unified.split_once('.') {
        Some((t, frac)) => {
            let mut millis = frac.to_string();
            while millis.len() < 3 {
                millis.push('0');
            }
            millis.truncate(3);
            (t, millis)
        }
        None => (unified.as_str(), "000".to_string()),
    };
    let parts: Vec<&str> = hms.split(':').collect();
    if parts.len() == 2 {
        format!("00:{:0>2}:{:0>2}{sep}{ms}", parts[0], parts[1])
    } else if parts.len() == 3 {
        format!("{:0>2}:{:0>2}:{:0>2}{sep}{ms}", parts[0], parts[1], parts[2])
    } else {
        raw.to_string()
    }
}
