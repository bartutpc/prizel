pub const APP_NAME: &str = "Prizel";
pub const APP_ID: &str = "com.prizel.app";
pub const CLI_NAME: &str = "prizel";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TEMP_DIR_PREFIX: &str = "prizel-job-";
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;

/// Parses a `major.minor.patch` semver string (with optional leading `v`/`V`,
/// `-prerelease`, and `+build` metadata).
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let trimmed = raw.trim();
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let without_build = without_v.split('+').next().unwrap_or(without_v);
    let (core, is_prerelease) = match without_build.split_once('-') {
        Some((c, pre)) if !pre.is_empty() => (c, true),
        Some((_, _)) => return None,
        None => (without_build, false),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, is_prerelease))
}

/// Returns `true` when `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some((cmaj, cmin, cpat, cpre)), Some((nmaj, nmin, npat, npre))) =
        (parse_semver(current), parse_semver(candidate))
    else {
        return false;
    };
    match (nmaj, nmin, npat).cmp(&(cmaj, cmin, cpat)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => cpre && !npre,
    }
}
