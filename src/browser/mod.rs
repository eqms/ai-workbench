//! Browser preview module
//!
//! Provides functionality to open files in the system browser
//! and convert Markdown to HTML for preview.

pub mod iterm_transfer;
pub mod markdown;
pub mod opener;
pub mod page_server;
pub mod pane_export;
pub mod pane_view;
pub mod pdf_export;
pub mod remote_open;
pub mod syntax;
pub mod template;
#[cfg(feature = "pdf-export")]
pub mod typst_pdf;

pub use markdown::*;
pub use opener::*;
pub use syntax::*;

/// Escape text for use in HTML element content and quoted attribute values.
///
/// File names, directory names and resolved paths come from whatever tree the
/// user browses, so a name like `<img src=x onerror=…>.rs` or a directory named
/// `x" onerror="…` must not become markup in the generated preview page.
pub(crate) fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Convert heading or anchor text to a URL-style slug (GitHub-flavored Markdown convention).
///
/// Used by both the HTML exporter (for `id=` attributes) and the Typst/PDF exporter
/// (for Typst labels). Shared here to keep both exporters in sync.
pub(crate) fn slugify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c
            } else if c == ' ' || c == '-' || c == '_' {
                '-'
            } else {
                '\0'
            }
        })
        .filter(|c| *c != '\0')
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The file `o` opens for `path`, plus the temp files it depends on.
///
/// Markdown and source code become a generated page; the handles keep it on
/// disk. Pages, PDFs and images are opened as they are, with no temp files.
/// Everything else is an error, never a fallback to the original file: the
/// system's default application for a script may be its interpreter.
pub fn preview_source(
    path: &std::path::Path,
    doc: &crate::config::DocumentConfig,
    project_name: &str,
) -> anyhow::Result<(std::path::PathBuf, Vec<tempfile::NamedTempFile>)> {
    let temp_files = if is_markdown(path) {
        markdown_to_html(path, doc, project_name)?
    } else if can_syntax_highlight(path) {
        vec![text_to_html(path, doc, project_name)?]
    } else if is_safe_to_open(path) {
        return Ok((path.to_path_buf(), Vec::new()));
    } else {
        anyhow::bail!("not a page, PDF or image");
    };
    let primary = temp_files
        .first()
        .ok_or_else(|| anyhow::anyhow!("no page was generated"))?;
    Ok((primary.path().to_path_buf(), temp_files))
}

#[cfg(test)]
mod preview_source_tests {
    use super::preview_source;
    use crate::config::DocumentConfig;
    use std::path::Path;

    fn source(path: &Path) -> anyhow::Result<(std::path::PathBuf, usize)> {
        preview_source(path, &DocumentConfig::default(), "test").map(|(p, t)| (p, t.len()))
    }

    #[test]
    fn a_pdf_is_opened_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("a.PDF");
        std::fs::write(&pdf, "%PDF").unwrap();
        assert_eq!(source(&pdf).unwrap(), (pdf, 0));
    }

    #[test]
    fn source_code_that_is_not_utf8_is_shown_and_never_opened_itself() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.py", "a.md"] {
            let file = dir.path().join(name);
            std::fs::write(&file, b"print('gr\xfc\xdfe')\n").unwrap();
            let (opened, temp_files) = source(&file).unwrap();
            assert_ne!(opened, file);
            assert_eq!(temp_files, 1);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_harmless_name_does_not_hide_a_script() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("run.command"), "#!/bin/sh\n").unwrap();
        std::fs::write(dir.path().join("page.html"), "<script></script>").unwrap();
        std::fs::create_dir(dir.path().join("Evil.app")).unwrap();
        for (link, target) in [
            ("a.pdf", "run.command"),
            ("b.png", "Evil.app"),
            ("c.pdf", "page.html"),
        ] {
            let link = dir.path().join(link);
            std::os::unix::fs::symlink(target, &link).unwrap();
            assert!(super::can_preview_in_browser(&link));
            assert!(source(&link).is_err(), "{link:?} would be opened");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_device_is_refused_instead_of_read() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["README.md", "a.py"] {
            let link = dir.path().join(name);
            std::os::unix::fs::symlink("/dev/zero", &link).unwrap();
            assert!(source(&link).is_err(), "{name} was read");
        }
    }

    #[test]
    fn an_oversized_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["README.md", "a.py"] {
            let path = dir.path().join(name);
            let file = std::fs::File::create(&path).unwrap();
            // Sparse, costs no disk.
            file.set_len(crate::safe_read::MAX_DOCUMENT_BYTES + 1)
                .unwrap();
            let message = source(&path).unwrap_err().to_string();
            assert_eq!(message, format!("{name} is larger than 20 MB"));
        }
    }
}
