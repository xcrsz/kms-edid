use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MARKER: &str = "# Added by kms-edid";

pub fn apply_loaderconf(path: &Path, line: &str) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();

    if path.exists() {
        let backup = backup_path(path);
        fs::write(&backup, &existing)
            .with_context(|| format!("Failed to write backup {}", backup.display()))?;
    }

    let mut out = String::new();
    for l in existing.lines() {
        if l.starts_with(MARKER) {
            continue;
        }
        if l.trim_start().starts_with("drm_kms_helper.edid_firmware=") {
            continue;
        }
        out.push_str(l);
        out.push('\n');
    }

    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(MARKER);
    out.push('\n');
    out.push_str(line);
    out.push('\n');

    fs::write(path, out).with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

pub fn revert_loaderconf(path: &Path) -> Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();

    if path.exists() {
        let backup = backup_path(path);
        fs::write(&backup, &existing)
            .with_context(|| format!("Failed to write backup {}", backup.display()))?;
    }

    let mut out = String::new();
    for l in existing.lines() {
        if l.starts_with(MARKER) {
            continue;
        }
        if l.trim_start().starts_with("drm_kms_helper.edid_firmware=") {
            continue;
        }
        out.push_str(l);
        out.push('\n');
    }

    fs::write(path, out).with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

fn backup_path(path: &Path) -> PathBuf {
    let ts = timestamp_secs();
    let name = match path.file_name().and_then(|s| s.to_str()) {
        Some(n) => n.to_string(),
        None => "loader.conf".to_string(),
    };
    let bak = format!("{}.bak.{}", name, ts);
    path.with_file_name(bak)
}

fn timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
