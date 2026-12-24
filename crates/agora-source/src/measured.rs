//! What `scripts/measure.sh` saved about a repository: small text files in its private
//! `lab/measure/` folder. Read only for `agora health`; nothing here runs a build.

use crate::SourceError;
use crate::health::Page;
use std::path::Path;

/// Where the results stand, from the repository's root.
pub const FOLDER: &str = "lab/measure";
/// A result is under 1 KB; a larger file is something else.
const MOST_BYTES: u64 = 1 << 14;

/// The saved results of the repository at `root`, by path; none when nothing was measured.
/// Links are not followed, so a result always lies in the repository it speaks of.
pub fn read(root: &Path) -> Result<Vec<Page>, SourceError> {
    let mut folder = root.to_path_buf();
    for part in FOLDER.split('/') {
        folder.push(part);
        match std::fs::symlink_metadata(&folder) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Ok(Vec::new()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(unread(&folder, e)),
        }
    }
    let failed = |e| unread(&folder, e);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata().map_err(failed)?;
        if !name.ends_with(".txt") || !meta.is_file() || meta.len() > MOST_BYTES {
            continue;
        }
        let text = std::fs::read(entry.path()).map_err(failed)?;
        out.push(Page {
            path: format!("{FOLDER}/{name}"),
            text: String::from_utf8_lossy(&text).into_owned(),
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn unread(path: &Path, e: std::io::Error) -> SourceError {
    SourceError::Read {
        path: path.into(),
        message: e.to_string(),
    }
}
