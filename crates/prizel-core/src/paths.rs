use crate::branding::{LEGACY_TEMP_DIR_PREFIX, TEMP_DIR_PREFIX};
use crate::config::ConflictPolicy;
use crate::error::PrizelError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

pub const MAX_FOLDER_SCAN_FILES: usize = 1000;
pub const MAX_FOLDER_SCAN_DEPTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandedInputFile {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandPathsResult {
    pub files: Vec<ExpandedInputFile>,
    pub truncated: bool,
    pub depth_limited: bool,
    pub skipped_symlinks: usize,
    pub skipped_hidden: usize,
}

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

fn is_hidden_or_system_entry(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower == "thumbs.db" || lower == "desktop.ini"
}

pub fn expand_input_paths(inputs: &[PathBuf]) -> ExpandPathsResult {
    expand_input_paths_with_limits(inputs, MAX_FOLDER_SCAN_FILES, MAX_FOLDER_SCAN_DEPTH)
}

pub fn expand_input_paths_with_limits(
    inputs: &[PathBuf],
    max_files: usize,
    max_depth: usize,
) -> ExpandPathsResult {
    let mut result = ExpandPathsResult::default();
    let mut seen_files: HashSet<PathBuf> = HashSet::new();
    let mut visited_dirs: HashSet<PathBuf> = HashSet::new();

    for raw in inputs {
        let Ok(sym_meta) = fs::symlink_metadata(raw) else {
            // Preserve missing/unreadable paths so inspect_file can report structured errors.
            if result.files.len() >= max_files {
                result.truncated = true;
                return result;
            }
            if seen_files.insert(raw.clone()) {
                result.files.push(ExpandedInputFile {
                    path: raw.clone(),
                    relative_dir: None,
                });
            }
            continue;
        };

        let is_symlink = sym_meta.file_type().is_symlink();
        let target_meta = if is_symlink {
            match fs::metadata(raw) {
                Ok(m) => m,
                Err(_) => {
                    result.skipped_symlinks += 1;
                    continue;
                }
            }
        } else {
            sym_meta
        };

        if target_meta.is_dir() {
            let canon_dir = match fs::canonicalize(raw) {
                Ok(p) => p,
                Err(_) => {
                    if is_symlink {
                        result.skipped_symlinks += 1;
                    }
                    continue;
                }
            };
            if !visited_dirs.insert(canon_dir) {
                if is_symlink {
                    result.skipped_symlinks += 1;
                }
                continue;
            }
            let root_rel = raw.file_name().map(PathBuf::from).unwrap_or_default();
            walk_input_dir(
                raw,
                &root_rel,
                0,
                max_files,
                max_depth,
                &mut seen_files,
                &mut visited_dirs,
                &mut result,
            );
            if result.truncated {
                return result;
            }
        } else if target_meta.is_file() {
            let canon_file = fs::canonicalize(raw).unwrap_or_else(|_| raw.clone());
            if !seen_files.insert(canon_file) {
                continue;
            }
            if result.files.len() >= max_files {
                result.truncated = true;
                return result;
            }
            result.files.push(ExpandedInputFile {
                path: raw.clone(),
                relative_dir: None,
            });
        }
    }

    result
}

#[allow(clippy::too_many_arguments)]
fn walk_input_dir(
    dir: &Path,
    rel_prefix: &Path,
    depth: usize,
    max_files: usize,
    max_depth: usize,
    seen_files: &mut HashSet<PathBuf>,
    visited_dirs: &mut HashSet<PathBuf>,
    result: &mut ExpandPathsResult,
) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    let mut entries: Vec<(String, PathBuf)> = read_dir
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, entry.path())
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    for (name, path) in entries {
        if is_hidden_or_system_entry(&name) {
            result.skipped_hidden += 1;
            continue;
        }

        let Ok(sym_meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let is_symlink = sym_meta.file_type().is_symlink();

        if is_symlink {
            let Ok(canon) = fs::canonicalize(&path) else {
                result.skipped_symlinks += 1;
                continue;
            };
            let Ok(target_meta) = fs::metadata(&canon) else {
                result.skipped_symlinks += 1;
                continue;
            };
            if target_meta.is_dir() {
                if visited_dirs.contains(&canon) {
                    result.skipped_symlinks += 1;
                    continue;
                }
                if depth >= max_depth {
                    result.depth_limited = true;
                    continue;
                }
                visited_dirs.insert(canon);
                let next_rel = rel_prefix.join(&name);
                walk_input_dir(
                    &path,
                    &next_rel,
                    depth + 1,
                    max_files,
                    max_depth,
                    seen_files,
                    visited_dirs,
                    result,
                );
                if result.truncated {
                    return;
                }
            } else if target_meta.is_file() {
                if !seen_files.insert(canon) {
                    continue;
                }
                if result.files.len() >= max_files {
                    result.truncated = true;
                    return;
                }
                let relative_dir = if rel_prefix.as_os_str().is_empty() {
                    None
                } else {
                    Some(rel_prefix.to_path_buf())
                };
                result.files.push(ExpandedInputFile { path, relative_dir });
            }
            continue;
        }

        if sym_meta.is_dir() {
            if depth >= max_depth {
                result.depth_limited = true;
                continue;
            }
            let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !visited_dirs.insert(canon) {
                continue;
            }
            let next_rel = rel_prefix.join(&name);
            walk_input_dir(
                &path,
                &next_rel,
                depth + 1,
                max_files,
                max_depth,
                seen_files,
                visited_dirs,
                result,
            );
            if result.truncated {
                return;
            }
        } else if sym_meta.is_file() {
            let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen_files.insert(canon) {
                continue;
            }
            if result.files.len() >= max_files {
                result.truncated = true;
                return;
            }
            let relative_dir = if rel_prefix.as_os_str().is_empty() {
                None
            } else {
                Some(rel_prefix.to_path_buf())
            };
            result.files.push(ExpandedInputFile { path, relative_dir });
        }
    }
}

/// Strips root, prefix, current-dir, and parent-dir traversal segments from a relative path.
pub fn sanitize_relative_dir(rel: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in rel.components() {
        if let Component::Normal(seg) = component {
            out.push(seg);
        }
    }
    out
}

/// Computes the effective output directory for a queued job.
/// Relative folder structure is applied only when a custom base output directory is active
/// and `preserve_folder_structure` is enabled.
pub fn resolve_effective_output_dir(
    base_output_dir: Option<&Path>,
    relative_dir: Option<&Path>,
    preserve_folder_structure: bool,
) -> Option<PathBuf> {
    let base = base_output_dir?;
    if !preserve_folder_structure {
        return Some(base.to_path_buf());
    }
    let Some(rel) = relative_dir else {
        return Some(base.to_path_buf());
    };
    let clean = sanitize_relative_dir(rel);
    if clean.as_os_str().is_empty() {
        Some(base.to_path_buf())
    } else {
        Some(base.join(clean))
    }
}

fn names_match(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    {
        a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        a == b
    }
}

pub fn is_same_file_path(source_input: &Path, candidate: &Path) -> bool {
    if source_input == candidate {
        return true;
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(source_input), fs::canonicalize(candidate)) {
        return a == b;
    }
    if let (Some(src_parent), Some(src_name), Some(cand_parent), Some(cand_name)) = (
        source_input.parent(),
        source_input.file_name(),
        candidate.parent(),
        candidate.file_name(),
    ) {
        let src_dir = fs::canonicalize(if src_parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            src_parent
        });
        let cand_dir = fs::canonicalize(if cand_parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            cand_parent
        });
        if let (Ok(sd), Ok(cd)) = (src_dir, cand_dir) {
            return sd == cd && names_match(src_name, cand_name);
        }
    }
    false
}

/// Resolves an output path while guaranteeing the source file is never overwritten,
/// even when `ConflictPolicy::Overwrite` is selected.
pub fn resolve_output_path_protected(
    dir: &Path,
    stem: &str,
    ext: &str,
    policy: ConflictPolicy,
    source_input: &Path,
) -> Result<PathBuf, PrizelError> {
    let initial = dir.join(format!("{stem}.{ext}"));
    let effective_stem = if is_same_file_path(source_input, &initial) {
        format!("{stem}_processed")
    } else {
        stem.to_string()
    };

    let candidate = dir.join(format!("{effective_stem}.{ext}"));
    if !candidate.exists() && !is_same_file_path(source_input, &candidate) {
        return Ok(candidate);
    }

    match policy {
        ConflictPolicy::Rename => {
            if !candidate.exists() && !is_same_file_path(source_input, &candidate) {
                return Ok(candidate);
            }
            let mut index = 1u64;
            loop {
                let next = dir.join(format!("{effective_stem}_{index}.{ext}"));
                if !next.exists() && !is_same_file_path(source_input, &next) {
                    return Ok(next);
                }
                index += 1;
            }
        }
        ConflictPolicy::Overwrite => {
            if is_same_file_path(source_input, &candidate) {
                let mut index = 1u64;
                loop {
                    let next = dir.join(format!("{effective_stem}_{index}.{ext}"));
                    if !is_same_file_path(source_input, &next) {
                        return Ok(next);
                    }
                    index += 1;
                }
            }
            Ok(candidate)
        }
        ConflictPolicy::Skip => Err(PrizelError::FileAlreadyExists {
            path: candidate.display().to_string(),
        }),
    }
}
