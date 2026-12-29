//! The file-reference rule: markdown links and path-shaped inline code spans
//! whose target looks like a local file but does not resolve to one.

use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::domain::Kind;
use crate::domain::fence::FenceTracker;
use crate::domain::lint::rule::Rule;
use crate::domain::lint::{FileContext, FindingSink, RULE_FILE_REFERENCE_MISSING};

/// Matches inline markdown links and images: `[text](target)` or
/// `![alt](target)`. Does not handle reference-style links (`[text][ref]`).
static LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[[^\]]*\]\(([^)]+)\)").expect("valid regex literal"));

/// Matches inline code spans: `` `text` ``. Does double duty: a span's contents
/// are masked out of the link scan, and are then read as a reference in their
/// own right. Fenced code blocks are excluded separately, by the FenceTracker.
static CODE_SPAN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"`([^`]+)`").expect("valid regex literal"));

/// Detects an absolute URI (`https://`, `mailto:`, `tel:`, and the like) so
/// those targets are left for a browser rather than checked as files.
static URI_SCHEME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*:").expect("valid regex literal"));

/// Applies to both AGENTS.md and SKILL.md, since a dangling reference breaks
/// the file's contract with the runtime regardless of kind.
///
/// References resolving outside the linted tree are left alone, like URLs and
/// absolute paths: lintmatter often runs in CI over a checkout it does not trust,
/// and stat-ing whatever path a file names would turn its markdown into a
/// probe for what exists on the host.
pub struct Missing;

impl Rule for Missing {
    fn id(&self) -> &'static str {
        RULE_FILE_REFERENCE_MISSING
    }

    fn applies_to(&self, _kind: Kind) -> bool {
        true
    }

    fn check(&self, ctx: &FileContext<'_>, sink: &mut FindingSink<'_>) {
        let path = &ctx.target.path;
        let dir = Path::new(path).parent().unwrap_or_else(|| Path::new(""));
        let root = ctx.abs_path(&ctx.target.root);
        let offset = if ctx.doc.frontmatter.present {
            ctx.doc.frontmatter.end_line
        } else {
            0
        };

        let mut fences = FenceTracker::default();
        ctx.doc
            .body
            .split('\n')
            .enumerate()
            .filter(|(_, line)| fences.scan_line(line))
            .flat_map(|(i, line)| line_targets(line).into_iter().map(move |t| (i, t)))
            .for_each(|(i, target)| {
                // Resolved lexically, so deciding whether a reference escapes
                // the tree costs no filesystem access of its own.
                let resolved = ctx.abs_path(&dir.join(&target));
                if !resolved.starts_with(&root) {
                    return;
                }
                sink.applies();
                if !ctx.exists(&root, &resolved) {
                    sink.error(
                        offset + i + 1,
                        format!("referenced file {target:?} does not exist"),
                    );
                }
            });
    }
}

/// The checkable file references on one line, deduplicated so a link and a
/// code span naming the same target report once.
fn line_targets(line: &str) -> Vec<String> {
    let masked = mask_code_spans(line);
    let links: Vec<String> = LINK_RE
        .captures_iter(&masked)
        .filter_map(|caps| link_target_path(&caps[1]))
        .collect();
    CODE_SPAN_RE
        .captures_iter(line)
        .filter_map(|caps| code_span_target_path(&caps[1]))
        .fold(links, |mut targets, target| {
            if !targets.contains(&target) {
                targets.push(target);
            }
            targets
        })
}

/// Blanks out inline code spans so link syntax shown inside backticks --
/// `` `[title](./example.md)` `` -- reads as the literal text it is rather than
/// as a reference. Masking rather than deleting keeps a code span used as a
/// link label, ``[`notes`](./notes.md)``, a link whose target is still checked.
///
/// The filler is `*` because `link_target_path` already rejects it: a masked
/// span sitting in a link's target position is then dropped, not reported as a
/// missing file named `****`.
fn mask_code_spans(line: &str) -> String {
    CODE_SPAN_RE
        .replace_all(line, |caps: &Captures<'_>| {
            "*".repeat(caps[0].chars().count())
        })
        .into_owned()
}

/// Extracts the file path a markdown link points at, or `None` when the link
/// is not a checkable local file reference: an absolute URL, an in-page
/// anchor, an absolute path, or a templated placeholder.
fn link_target_path(raw: &str) -> Option<String> {
    let mut target = raw.trim().to_string();
    if let Some(rest) = target.strip_prefix('<')
        && let Some(end) = rest.find('>')
    {
        target = rest[..end].to_string();
    }
    if let Some(sp) = target.find([' ', '\t']) {
        target.truncate(sp);
    }
    if target.is_empty() || target.starts_with('#') {
        return None;
    }
    if URI_SCHEME_RE.is_match(&target) || target.starts_with("//") {
        return None;
    }
    if let Some(frag) = target.find(['#', '?']) {
        target.truncate(frag);
    }
    if target.is_empty()
        || Path::new(&target).is_absolute()
        || target.contains(['{', '}', '$', '*'])
    {
        return None;
    }
    Some(target)
}

/// Extracts a checkable file path from an inline code span, or `None` when
/// the span is not clearly a relative file reference. Narrowly scoped to
/// avoid false positives on flags, identifiers, and shell snippets: the span
/// must be a single whitespace-free token starting with `./` or `../` and
/// ending in a file extension.
fn code_span_target_path(raw: &str) -> Option<String> {
    let target = raw.trim();
    if target.is_empty() || target.chars().any(char::is_whitespace) {
        return None;
    }
    if !(target.starts_with("./") || target.starts_with("../")) {
        return None;
    }
    if target.contains(['{', '}', '$', '*', '#', '?']) {
        return None;
    }
    let last_seg = target.rsplit('/').next().unwrap_or(target);
    let (_, ext) = last_seg.rsplit_once('.')?;
    if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(target.to_string())
}

#[cfg(test)]
mod tests {
    use super::{code_span_target_path, link_target_path};

    #[test]
    fn link_targets_only_include_checkable_local_files() {
        for raw in [
            "",
            "#section",
            "https://example.com/a",
            "//example.com/a",
            "/absolute.md",
            "./{name}.md",
        ] {
            assert_eq!(link_target_path(raw), None, "{raw:?}");
        }
        assert_eq!(
            link_target_path("./guide.md#section").as_deref(),
            Some("./guide.md")
        );
        assert_eq!(
            link_target_path("<./guide.md> title").as_deref(),
            Some("./guide.md")
        );
    }

    #[test]
    fn code_spans_require_a_single_relative_file_with_an_extension() {
        for raw in [
            "",
            "./two words.md",
            "notes.md",
            "./no-extension",
            "./file.",
            "./file.m-d",
            "./{name}.md",
        ] {
            assert_eq!(code_span_target_path(raw), None, "{raw:?}");
        }
        assert_eq!(
            code_span_target_path("../guide.md").as_deref(),
            Some("../guide.md")
        );
    }
}
