use crate::engines::EngineId;
use crate::error::PrizelError;
use crate::format::Format;
use std::fs;
use std::path::Path;

pub fn convert_subtitle_sync(
    input: &Path,
    source: Format,
    target: Format,
    staged_out: &Path,
) -> Result<(), PrizelError> {
    let raw = fs::read_to_string(input).map_err(|source_err| PrizelError::Io {
        path: input.display().to_string(),
        source: source_err,
    })?;
    let content = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");

    let converted = match (source, target) {
        (Format::Srt, Format::Vtt) => srt_to_vtt(&content),
        (Format::Vtt, Format::Srt) => vtt_to_srt(&content),
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "Desteklenmeyen altyazı dönüşümü: {} → {}",
                source.label(),
                target.label()
            )));
        }
    };

    if converted.trim().is_empty() {
        return Err(PrizelError::EmptyOutput {
            engine: EngineId::NativeRust.display_name().to_string(),
        });
    }

    fs::write(staged_out, converted.as_bytes()).map_err(|source_err| PrizelError::Io {
        path: staged_out.display().to_string(),
        source: source_err,
    })
}

fn split_blocks(input: &str) -> Vec<Vec<&str>> {
    let mut blocks = Vec::new();
    let mut current = Vec::new();

    for raw_line in input.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line);
        }
    }

    if !current.is_empty() {
        blocks.push(current);
    }

    blocks
}

fn matches_vtt_keyword(line: &str, keyword: &str) -> bool {
    line.strip_prefix(keyword)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t'))
}

fn is_timestamp_token(token: &str) -> bool {
    let (hms, frac_ok) = match token.split_once(['.', ',']) {
        Some((hms, frac)) => (hms, !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit())),
        None => (token, true),
    };
    if !frac_ok {
        return false;
    }

    let mut count = 0usize;
    for part in hms.split(':') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        count += 1;
    }
    count == 2 || count == 3
}

fn parse_vtt_timing(line: &str) -> Option<(&str, &str)> {
    let (start_raw, rest) = line.split_once("-->")?;
    let start = start_raw.trim();
    let end = rest.split_whitespace().next()?;
    if is_timestamp_token(start) && is_timestamp_token(end) {
        Some((start, end))
    } else {
        None
    }
}

fn srt_to_vtt(input: &str) -> String {
    let mut out = String::from("WEBVTT\n\n");
    let mut cue_count = 0usize;

    for lines in split_blocks(input) {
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
    let mut cue_index = 0usize;

    for (block_idx, lines) in split_blocks(input).into_iter().enumerate() {
        let first = lines[0].trim();
        if matches_vtt_keyword(first, "NOTE") {
            continue;
        }

        let timing = parse_vtt_timing(lines[0])
            .map(|t| (0usize, t))
            .or_else(|| {
                lines
                    .get(1)
                    .and_then(|line| parse_vtt_timing(line))
                    .map(|t| (1usize, t))
            });

        if block_idx == 0 && matches_vtt_keyword(first, "WEBVTT") && timing.is_none() {
            continue;
        }
        if (first == "STYLE" || first == "REGION") && timing.is_none() {
            continue;
        }

        let Some((time_idx, (start_raw, end_raw))) = timing else {
            continue;
        };
        let start = normalize_timestamp(start_raw, ',');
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtt_to_srt_preserves_metadata_prefixed_cue_ids() {
        let input = "\
WEBVTT

NOTE this is a comment

NOTE_1
00:01.000 --> 00:02.000
First cue

STYLE_1
00:02.500 --> 00:03.000
Second cue

REGION_1
00:03.500 --> 00:04.000
Third cue

WEBVTT_1
00:04.500 --> 00:05.000
Fourth cue

ordinary
00:05.500 --> 00:06.000
Fifth cue
";
        let expected = "\
1
00:00:01,000 --> 00:00:02,000
First cue

2
00:00:02,500 --> 00:00:03,000
Second cue

3
00:00:03,500 --> 00:00:04,000
Third cue

4
00:00:04,500 --> 00:00:05,000
Fourth cue

5
00:00:05,500 --> 00:00:06,000
Fifth cue
";
        assert_eq!(vtt_to_srt(input), expected);
    }

    #[test]
    fn vtt_to_srt_skips_real_metadata_and_comment_blocks() {
        let input = "\
WEBVTT - Title
Kind: captions

NOTE
00:00.500 --> 00:00.900
Disabled

NOTE\tTabbed

STYLE
::cue {
  /* --> */
  color: yellow;
}
   
REGION
id:top
width:40%

STYLE
00:05.000 --> 00:06.000
Literal style id

REGION
00:06.500 --> 00:07.500
Literal region id

00:08.000 --> 00:09.000
No id cue
";
        let expected = "\
1
00:00:05,000 --> 00:00:06,000
Literal style id

2
00:00:06,500 --> 00:00:07,500
Literal region id

3
00:00:08,000 --> 00:00:09,000
No id cue
";
        assert_eq!(vtt_to_srt(input), expected);
    }

    #[test]
    fn srt_to_vtt_handles_whitespace_blank_lines() {
        let input = "1\n00:00:01,250 --> 00:00:03,500 align:start\nHello\n   \n2\n00:00:04,000 --> 00:00:05,100\nWorld\n";
        let expected = "\
WEBVTT

00:00:01.250 --> 00:00:03.500 align:start
Hello

00:00:04.000 --> 00:00:05.100
World
";
        assert_eq!(srt_to_vtt(input), expected);
    }
}
