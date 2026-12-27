use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use tempfile::NamedTempFile;

// Stage on the same filesystem so a failed write cannot truncate the
// previous lockfile, baseline, or recovery copy.
fn stage(path: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let file = stage(path, bytes)?;
    if let Ok(metadata) = path.metadata() {
        file.as_file().set_permissions(metadata.permissions())?;
    }
    file.persist(path)
        .with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

pub fn create_backup(path: &Path, bytes: &[u8]) -> Result<()> {
    stage(path, bytes)?
        .persist_noclobber(path)
        .with_context(|| format!("cannot create exclusive backup {}", path.display()))?;
    Ok(())
}
