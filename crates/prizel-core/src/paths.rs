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
