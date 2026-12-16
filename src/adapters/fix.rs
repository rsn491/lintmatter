//! Repairs unambiguous missing references reported by the linter.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::adapters::discover::{self, DiscoverError};
use crate::domain::FileResult;
use crate::domain::lint::RULE_FILE_REFERENCE_MISSING;
use crate::domain::lint::rules::references::reference_spans;
use crate::utils::{clean_path, to_slash};

#[derive(Debug, thiserror::Error)]
pub(super) enum FixError {
    #[error(transparent)]
    Discovery(#[from] DiscoverError),
    #[error("cannot fix {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> FixError + '_ {
    |source| FixError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Applies fixes only to references that produced a missing-file finding.
pub(super) fn apply(
    results: &[FileResult],
    paths: &[String],
    excludes: &[String],
    cwd: &Path,
) -> Result<bool, FixError> {
    if !results.iter().any(|r| {
        r.findings
            .iter()
            .any(|f| f.rule == RULE_FILE_REFERENCE_MISSING)
    }) {
        return Ok(false);
    }
    let targets = discover::find(paths, excludes)?;
    let mut candidates: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    let mut changed = false;
    for result in results {
        let Some(target) = targets.iter().find(|t| t.path == result.path) else {
            continue;
        };
        let findings: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.rule == RULE_FILE_REFERENCE_MISSING)
            .collect();
        if findings.is_empty() {
            continue;
        }
        let root = clean_path(&cwd.join(&target.root));
        if !candidates.contains_key(&root) {
            candidates.insert(root.clone(), discover::candidate_files(&root, excludes)?);
        }
        let Some(files) = candidates.get(&root) else {
            continue;
        };
        let path = Path::new(&target.path);
        // Do not follow a target that has been replaced with a symlink.
        if !fs::symlink_metadata(path)
            .map_err(io_error(path))?
            .file_type()
            .is_file()
        {
            continue;
        }
        let bytes = fs::read(path).map_err(io_error(path))?;
        let Ok(source) = String::from_utf8(bytes) else {
            continue;
        };
        let dir = clean_path(&cwd.join(path))
            .parent()
            .map_or_else(|| cwd.to_path_buf(), Path::to_path_buf);
        let mut edits = Vec::new();
        let mut offset = 0;
        for (index, line) in source.split_inclusive('\n').enumerate() {
            for (range, reference) in reference_spans(line) {
                if !findings.iter().any(|f| {
                    f.line == index + 1
                        && f.message == format!("referenced file {reference:?} does not exist")
                }) {
                    continue;
                }
                let Some(name) = Path::new(&reference).file_name() else {
                    continue;
                };
                let mut matches = files.iter().filter(|p| p.file_name() == Some(name));
                let Some(candidate) = matches.next() else {
                    continue;
                };
                if matches.next().is_some() {
                    continue;
                }
                if let Some(replacement) = relative_path(candidate, &dir) {
                    edits.push((offset + range.start..offset + range.end, replacement));
                }
            }
            offset += line.len();
        }
        if !edits.is_empty() {
            edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
            let mut updated = source;
            for (range, replacement) in edits {
                updated.replace_range(range, &replacement);
            }
            fs::write(path, updated).map_err(io_error(path))?;
            changed = true;
        }
    }
    Ok(changed)
}

fn relative_path(target: &Path, dir: &Path) -> Option<String> {
    let target: Vec<_> = target.components().collect();
    let dir: Vec<_> = dir.components().collect();
    let common = target.iter().zip(&dir).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let mut relative = PathBuf::new();
    for _ in common..dir.len() {
        relative.push("..");
    }
    for component in target.iter().skip(common) {
        relative.push(component.as_os_str());
    }
    let result = to_slash(&relative);
    Some(if result.starts_with("../") {
        result
    } else {
        format!("./{result}")
    })
}
