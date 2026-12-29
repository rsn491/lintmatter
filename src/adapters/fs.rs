//! The local filesystem, behind the ports that read sources and probe paths.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::application::{PathProbe, SourceReader};

/// Reads files and checks paths on the machine lintmatter runs on.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalFs;

/// Far above any real instruction file; it only bounds what a hostile tree
/// can make a run hold in memory.
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

impl SourceReader for LocalFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let file = File::open(path)?;
        // A FIFO or device named like an instruction file would block or never
        // end, so only regular files are read.
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("not a regular file"));
        }
        let mut buf = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > MAX_FILE_BYTES {
            return Err(io::Error::other("file is larger than 4 MiB"));
        }
        Ok(buf)
    }
}

impl PathProbe for LocalFs {
    fn exists(&self, root: &Path, path: &Path) -> bool {
        // The rule checks containment lexically, but a symlink inside the tree
        // can still lead out of it. Resolve the deepest part of the path that
        // exists: if that lands outside the root, answer "exists" whatever is
        // beyond it, so the answer carries nothing about the host.
        let Ok(root) = std::fs::canonicalize(root) else {
            return std::fs::metadata(path).is_ok();
        };
        match path.ancestors().find_map(|a| std::fs::canonicalize(a).ok()) {
            Some(real) if !real.starts_with(&root) => true,
            _ => std::fs::metadata(path).is_ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_accepts_the_limit_and_rejects_larger_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("AGENTS.md");
        let limit = 4 * 1024 * 1024;
        std::fs::write(&path, vec![b'x'; limit]).unwrap();
        assert_eq!(LocalFs.read(&path).unwrap().len(), limit);

        std::fs::write(&path, vec![b'x'; limit + 1]).unwrap();
        assert_eq!(
            LocalFs.read(&path).unwrap_err().to_string(),
            "file is larger than 4 MiB"
        );
    }

    #[test]
    fn probe_distinguishes_existing_and_missing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let present = dir.path().join("present");
        let missing = dir.path().join("missing");
        std::fs::write(&present, "").unwrap();

        assert!(LocalFs.exists(dir.path(), &present));
        assert!(!LocalFs.exists(dir.path(), &missing));
    }

    #[cfg(unix)]
    #[test]
    fn probe_does_not_disclose_paths_outside_root_through_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(outside.path(), &link).unwrap();

        assert!(LocalFs.exists(root.path(), &link.join("missing")));
    }
}
