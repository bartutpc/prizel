use crate::branding::{LEGACY_TEMP_DIR_PREFIX, TEMP_DIR_PREFIX};
use crate::config::ConflictPolicy;
use crate::error::PrizelError;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct TempJobDir {
    root: PathBuf,
    profile: PathBuf,
    input: PathBuf,
    output: PathBuf,
}

impl TempJobDir {
    pub fn new() -> Result<Self, PrizelError> {
        Self::new_in(&std::env::temp_dir())
    }

    pub fn new_in(base: &Path) -> Result<Self, PrizelError> {
        let root = base.join(format!("{TEMP_DIR_PREFIX}{}", Uuid::new_v4()));
        let profile = root.join("profile");
        let input = root.join("in");
        let output = root.join("out");

        for dir in [&root, &profile, &input, &output] {
            fs::create_dir_all(dir).map_err(|source| PrizelError::Io {
                path: dir.display().to_string(),
                source,
            })?;
        }

        Ok(Self {
            root,
            profile,
            input,
            output,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn profile_dir(&self) -> &Path {
        &self.profile
    }

    pub fn in_dir(&self) -> &Path {
        &self.input
    }

    pub fn out_dir(&self) -> &Path {
        &self.output
    }

    #[cfg(feature = "external-tools")]
    pub fn profile_file_url(&self) -> Result<String, PrizelError> {
        url::Url::from_directory_path(&self.profile)
            .map(|u| u.to_string())
            .map_err(|()| {
                PrizelError::InvalidInput(format!(
                    "Geçici profil URL'si oluşturulamadı: {}",
                    self.profile.display()
                ))
            })
    }
}

impl Drop for TempJobDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Removes leftover `prizel-job-*` and legacy `morpho-job-*` directories from previous crashes or forced exits.
pub fn cleanup_stale_temp_dirs() -> usize {
    cleanup_stale_temp_dirs_in(&std::env::temp_dir())
}

pub fn cleanup_stale_temp_dirs_in(base: &Path) -> usize {
    let Ok(entries) = fs::read_dir(base) else {
        return 0;
    };

    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with(TEMP_DIR_PREFIX) && !name_str.starts_with(LEGACY_TEMP_DIR_PREFIX) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() && fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn resolve_unique_output_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let candidate = dir.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }

    let mut index = 1u64;
    loop {
        let next = dir.join(format!("{stem}_{index}.{ext}"));
        if !next.exists() {
            return next;
        }
        index += 1;
    }
}

pub fn resolve_output_path(
    dir: &Path,
    stem: &str,
    ext: &str,
    policy: ConflictPolicy,
) -> Result<PathBuf, PrizelError> {
    let candidate = dir.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return Ok(candidate);
    }

    match policy {
        ConflictPolicy::Rename => Ok(resolve_unique_output_path(dir, stem, ext)),
        ConflictPolicy::Overwrite => Ok(candidate),
        ConflictPolicy::Skip => Err(PrizelError::FileAlreadyExists {
            path: candidate.display().to_string(),
        }),
    }
}

pub fn resolve_output_dir_path(
    parent: &Path,
    base_name: &str,
    policy: ConflictPolicy,
) -> Result<PathBuf, PrizelError> {
    let candidate = parent.join(base_name);
    if !candidate.exists() {
        return Ok(candidate);
    }

    match policy {
        ConflictPolicy::Rename => {
            let mut index = 1u64;
            loop {
                let next = parent.join(format!("{base_name}_{index}"));
                if !next.exists() {
                    return Ok(next);
                }
                index += 1;
            }
        }
        ConflictPolicy::Overwrite => Ok(candidate),
        ConflictPolicy::Skip => Err(PrizelError::FileAlreadyExists {
            path: candidate.display().to_string(),
        }),
    }
}

/// Moves a file across filesystems safely (handles EXDEV by copying then deleting).
pub fn move_file_cross_fs(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }

    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            if let Err(err) = fs::copy(src, dst) {
                let _ = fs::remove_file(dst);
                return Err(err);
            }
            fs::remove_file(src)?;
            Ok(())
        }
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn normalize_file_uri_path(decoded: &str, windows_mode: bool) -> String {
    if windows_mode {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 4
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
            && bytes[3] == b'/'
        {
            return decoded[1..].to_string();
        }
    }
    decoded.to_string()
}

/// Extracts existing, deduplicated regular file paths from CLI arguments.
/// Supports `file://` URIs (with UTF-8 percent-decoding), relative paths resolved
/// against `cwd`, and `--` to allow filenames starting with `-`.
pub fn extract_file_args<I, S>(args: I, cwd: Option<&Path>) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut after_double_dash = false;
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for raw in args.into_iter().skip(1) {
        let arg = raw.as_ref();
        if !after_double_dash {
            if arg == "--" {
                after_double_dash = true;
                continue;
            }
            if arg.is_empty() || arg.starts_with('-') {
                continue;
            }
        } else if arg.is_empty() {
            continue;
        }

        let decoded = if let Some(rest) = arg.strip_prefix("file://localhost") {
            normalize_file_uri_path(&percent_decode_utf8(rest), cfg!(windows))
        } else if let Some(rest) = arg.strip_prefix("file://") {
            normalize_file_uri_path(&percent_decode_utf8(rest), cfg!(windows))
        } else {
            arg.to_string()
        };

        let candidate = PathBuf::from(&decoded);
        let resolved = if candidate.is_relative() {
            match cwd {
                Some(base) => base.join(&candidate),
                None => candidate,
            }
        } else {
            candidate
        };

        if !resolved.is_file() {
            continue;
        }

        let final_path = fs::canonicalize(&resolved).unwrap_or(resolved);
        let key = final_path.to_string_lossy().into_owned();
        if seen.insert(key.clone()) {
            result.push(key);
        }
    }

    result
}
