//! Syntax-highlighted HTML preview for text files
//!
//! Uses syntect for syntax highlighting with support for 500+ languages.
//! Delegates file type detection to the central `syntax_registry` module.

use anyhow::Result;
use std::path::Path;
use syntect::{highlighting::ThemeSet, parsing::SyntaxSet};

use crate::config::DocumentConfig;

/// CSS class prefix of the highlighted code, so syntect's class names cannot
/// collide with the page's own (`.comment`, `.string`, …).
const CLASS_PREFIX: &str = "sy-";

/// syntect theme per page theme. `auto` uses the light one, and the dark one
/// when the system is dark.
const LIGHT_THEME: &str = "InspiredGitHub";
const DARK_THEME: &str = "base16-ocean.dark";
const SEPIA_THEME: &str = "Solarized (light)";

/// Put every selector of a syntect stylesheet under `scopes`
/// (`.sy-comment {` → `html[data-theme="dark"] .sy-comment {`), so one page
/// can carry the colours of all themes and the theme switch picks them.
fn scope_css(css: &str, scopes: &[&str]) -> String {
    let mut out = String::with_capacity(css.len() * scopes.len());
    for line in css.lines() {
        match line.trim_end().strip_suffix('{') {
            Some(selectors) if !line.trim_start().starts_with("/*") => {
                let scoped: Vec<String> = selectors
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .flat_map(|sel| scopes.iter().map(move |scope| format!("{} {}", scope, sel)))
                    .collect();
                out.push_str(&scoped.join(", "));
                out.push_str(" {\n");
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// Highlighting colours for all four page themes.
fn themed_css(ts: &ThemeSet) -> Result<String> {
    use syntect::html::{css_for_theme_with_class_style, ClassStyle};
    let style = ClassStyle::SpacedPrefixed {
        prefix: CLASS_PREFIX,
    };
    let css_of = |name: &str| -> Result<String> {
        let theme = ts
            .themes
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("syntax theme {} missing", name))?;
        Ok(css_for_theme_with_class_style(theme, style)?)
    };
    let light = css_of(LIGHT_THEME)?;
    let dark = css_of(DARK_THEME)?;
    let sepia = css_of(SEPIA_THEME)?;
    let mut css = String::new();
    css.push_str(&scope_css(
        &light,
        &["html[data-theme=\"light\"]", "html[data-theme=\"auto\"]"],
    ));
    css.push_str(&scope_css(&dark, &["html[data-theme=\"dark\"]"]));
    css.push_str("@media (prefers-color-scheme: dark) {\n");
    css.push_str(&scope_css(&dark, &["html[data-theme=\"auto\"]"]));
    css.push_str("}\n");
    css.push_str(&scope_css(&sepia, &["html[data-theme=\"sepia\"]"]));
    Ok(css)
}

/// Check if file can be syntax-highlighted via syntect
pub fn can_syntax_highlight(path: &Path) -> bool {
    let ss = SyntaxSet::load_defaults_newlines();
    crate::syntax_registry::is_known_text_file(path, &ss)
}

/// Convert text file to HTML with syntax highlighting.
/// Returns a `NamedTempFile` handle (O_EXCL, auto-deleted on drop).
/// Caller must keep the handle alive until the browser has opened the file.
pub fn text_to_html(
    path: &Path,
    doc: &DocumentConfig,
    project_name: &str,
) -> Result<tempfile::NamedTempFile> {
    use std::io::Write;

    let content = crate::safe_read::read_document_lossy(path)?;
    let ss = SyntaxSet::load_defaults_newlines();
    let ts = ThemeSet::load_defaults();

    // Get syntax for this file via central registry
    let syntax = crate::syntax_registry::find_syntax_for_path(path, &ss);

    // Classes instead of inline colours, so the page's theme switch recolours
    // the code too.
    let mut generator = syntect::html::ClassedHTMLGenerator::new_with_class_style(
        syntax,
        &ss,
        syntect::html::ClassStyle::SpacedPrefixed {
            prefix: CLASS_PREFIX,
        },
    );
    for line in syntect::util::LinesWithEndings::from(&content) {
        generator.parse_html_for_line_which_includes_newline(line)?;
    }
    let highlighted = generator.finalize();

    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");
    let language = crate::syntax_registry::display_name_for_path(path, &ss);
    let size = format_file_size(content.len());
    let lines = content.lines().count();

    let mut css = themed_css(&ts)?;
    css.push_str(&format!(
        "pre.{p}code {{ padding: 1em 1.2em; border-radius: 6px; line-height: {lh}; overflow-x: auto; }}\n",
        p = CLASS_PREFIX,
        lh = doc.sizes.code_line_height
    ));
    // The page frame escapes title and meta; the code is syntect's escaped
    // output.
    let body = format!(
        "<pre class=\"{}code\">{}</pre>\n",
        CLASS_PREFIX, highlighted
    );
    let meta = format!("{} · {} · {} lines", language, size, lines);
    let html = crate::browser::pane_view::page_with(
        doc,
        filename,
        &meta,
        None,
        &body,
        &crate::browser::pane_view::PageExtras {
            css: &css,
            ..Default::default()
        },
    );

    // Create secure temp file (O_EXCL) and write content
    let mut tmp = crate::browser::pdf_export::default_preview_file(path, project_name)?;
    tmp.write_all(html.as_bytes())?;
    tmp.flush()?;
    Ok(tmp)
}

/// Format file size in human-readable form
fn format_file_size(bytes: usize) -> String {
    const KB: usize = 1024;
    const MB: usize = KB * 1024;

    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file name is attacker-controlled when the tree came from someone
    /// else; it lands in `<title>` and the page header.
    #[cfg(unix)]
    #[test]
    fn test_file_name_is_escaped_in_preview_page() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("<img src=x onerror=alert(1)>.rs");
        std::fs::write(&path, "fn main() {}\n").unwrap();

        let tmp = text_to_html(&path, &DocumentConfig::default(), "test").unwrap();
        let html = std::fs::read_to_string(tmp.path()).unwrap();
        assert!(!html.contains("<img src=x"), "file name became markup");
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;.rs"));
    }

    #[test]
    fn test_can_syntax_highlight() {
        // Common code files (verified in syntect defaults)
        assert!(can_syntax_highlight(Path::new("test.rs")));
        assert!(can_syntax_highlight(Path::new("test.py")));
        assert!(can_syntax_highlight(Path::new("test.js")));
        assert!(can_syntax_highlight(Path::new("test.java")));
        assert!(can_syntax_highlight(Path::new("test.c")));
        assert!(can_syntax_highlight(Path::new("test.cpp")));
        assert!(can_syntax_highlight(Path::new("test.h")));
        assert!(can_syntax_highlight(Path::new("test.rb")));

        // Config files (yaml/json supported by default)
        assert!(can_syntax_highlight(Path::new("config.yaml")));
        assert!(can_syntax_highlight(Path::new("config.json")));

        // Shell scripts
        assert!(can_syntax_highlight(Path::new("script.sh")));

        // Web files
        assert!(can_syntax_highlight(Path::new("page.html")));
        assert!(can_syntax_highlight(Path::new("style.css")));
        assert!(can_syntax_highlight(Path::new("data.xml")));

        // Special files by name
        assert!(can_syntax_highlight(Path::new("Makefile")));
        assert!(can_syntax_highlight(Path::new("Dockerfile")));

        // NEW: Config/text files via registry
        assert!(can_syntax_highlight(Path::new("config.toml")));
        assert!(can_syntax_highlight(Path::new("nginx.conf")));
        assert!(can_syntax_highlight(Path::new("settings.ini")));
        assert!(can_syntax_highlight(Path::new("settings.cfg")));
        assert!(can_syntax_highlight(Path::new("app.log")));
        assert!(can_syntax_highlight(Path::new("data.csv")));
        assert!(can_syntax_highlight(Path::new("unit.service")));
        assert!(can_syntax_highlight(Path::new("main.tf")));
        assert!(can_syntax_highlight(Path::new(".bashrc")));
        assert!(can_syntax_highlight(Path::new(".gitignore")));
        assert!(can_syntax_highlight(Path::new(".env.local")));

        // Non-text files should return false
        assert!(!can_syntax_highlight(Path::new("image.png")));
        assert!(!can_syntax_highlight(Path::new("binary.exe")));
        assert!(!can_syntax_highlight(Path::new("document.pdf")));
    }

    #[test]
    fn test_format_file_size() {
        assert_eq!(format_file_size(500), "500 B");
        assert_eq!(format_file_size(1024), "1.0 KB");
        assert_eq!(format_file_size(1536), "1.5 KB");
        assert_eq!(format_file_size(1048576), "1.0 MB");
    }

    #[test]
    fn scope_css_prefixes_every_selector() {
        let css = "/*\n * theme\n */\n.sy-a, .sy-b .sy-c {\n color: #fff;\n}\n";
        let scoped = scope_css(css, &["html[x]", "html[y]"]);
        assert!(scoped
            .contains("html[x] .sy-a, html[y] .sy-a, html[x] .sy-b .sy-c, html[y] .sy-b .sy-c {"));
        assert!(scoped.contains(" color: #fff;"));
        assert!(scoped.contains(" * theme"));
    }

    #[test]
    fn preview_carries_colours_for_every_theme_and_the_configured_look() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("main.rs");
        std::fs::write(&path, "fn main() { let x = 1; }\n").unwrap();
        let mut doc = DocumentConfig::default();
        doc.reader.theme = "sepia".into();
        doc.reader.font_size = "19px".into();
        let tmp = text_to_html(&path, &doc, "test").unwrap();
        let html = std::fs::read_to_string(tmp.path()).unwrap();
        assert!(html.contains("data-theme=\"sepia\" style=\"--reader-size: 19px\""));
        for theme in ["light", "dark", "sepia", "auto"] {
            assert!(
                html.contains(&format!("html[data-theme=\"{}\"] .sy-", theme)),
                "no colours for {}",
                theme
            );
        }
        assert!(html.contains("class=\"sy-"), "code is not classed");
        assert!(!html.contains("style=\"color:"), "inline colours left");
        assert!(html.contains("id=\"theme\""), "theme switch missing");
    }
}
