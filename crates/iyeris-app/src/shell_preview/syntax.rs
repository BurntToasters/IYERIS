//! Syntax-highlighting failure inventory, recorded before implementation.
//!
//! - Wrong extension aliases leave known code plain or misclassify ordinary text; map only
//!   renderer-supported languages and leave unknown formats unchanged.
//! - The disabled preference still colours code or cannot be changed; gate rendering and persist
//!   a reachable, accessible settings control.
//! - Rendered glyphs stay monochrome when enabled or keep syntax colours when disabled; compare
//!   screenshot pixels only inside the accessibility bounds of the source text.
//! - Token slicing changes whitespace/newlines or splits UTF-8; style byte ranges over the
//!   original string and validate every boundary.
//! - Truncated preview highlights bytes outside the displayed source; consume only captured text.
//! - Huge, token-dense input slows layout or allocates unbounded spans; keep the existing read
//!   caps, cap styled ranges, and reuse bounded cached lexer results.
//! - Theme changes produce low-contrast colours; derive token hues from the active text palette.
//! - Accessibility and copy expose token fragments instead of source; keep one text node whose
//!   label and contents are byte-for-byte the loaded source.
//! - The framework normalizes a text primitive's accessibility role; cases must assert its
//!   exposed role while retaining the exact source label.
//! - Markdown's rendered presentation changes or its source toggle loses highlighting; style
//!   only source mode and keep the native rendered Markdown path intact.
//! - A renderer-supported alias cannot reach highlighting because native file classification
//!   rejects it or treats it as unsupported; test a Scala file before expanding the map.
//! - Preview and Quick Look leak state or highlight a stale file; derive output from each surface's
//!   own already-validated PreviewState and key the syntax cache by language and exact source.

use rune::tok::{Theme, type_};
use rune::{El, Span, text};

const MAX_HIGHLIGHT_BYTES: usize = 100 * 1024;
const MAX_HIGHLIGHT_SPANS: usize = 16 * 1024;

pub(crate) fn source_text(
    source: &str,
    path: &str,
    enabled: bool,
    key: &'static str,
    theme: &Theme,
) -> El {
    let highlights = highlight_source(enabled, path, source, theme);
    let mut element = text(source.to_owned())
        .key(key)
        .role("text")
        .label(source.to_owned())
        .font(type_::BODY.mono())
        .color(theme.text)
        .w_full();
    if let Some(highlights) = highlights {
        element = element.spans(highlights);
    }
    element
}

fn highlight_source(enabled: bool, path: &str, source: &str, theme: &Theme) -> Option<Vec<Span>> {
    if !enabled {
        return None;
    }

    let language = language_for_path(path)?;
    if !rune_kit::syntax::known(language) {
        return None;
    }

    let source = bounded_source(source);
    if source.is_empty() {
        return None;
    }
    let highlights = rune_kit::syntax::highlight(Some(language), source);
    if highlights.is_empty() {
        return None;
    }

    let dark = theme.text.to_oklab()[0] >= 0.6;
    let syntax_theme = rune_kit::syntax::SyntaxTheme::neutral(dark);
    let spans = syntax_theme.spans(&highlights[..highlights.len().min(MAX_HIGHLIGHT_SPANS)], 0);
    (!spans.is_empty()).then_some(spans)
}

fn language_for_path(path: &str) -> Option<&'static str> {
    let name = path.rsplit(['/', '\\']).next()?;
    if name.eq_ignore_ascii_case("cmakelists.txt") {
        return Some("cmake");
    }
    let extension = name
        .rsplit_once('.')
        .map_or(name, |(_, extension)| extension);
    let extension = extension.to_ascii_lowercase();
    Some(match extension.as_str() {
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "ts" | "tsx" => "typescript",
        "py" | "pyw" => "python",
        "rb" => "ruby",
        "go" => "go",
        "rs" => "rust",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "scala" => "scala",
        "swift" => "swift",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" => "cpp",
        "cs" => "csharp",
        "php" => "php",
        "r" => "r",
        "lua" => "lua",
        "perl" | "pl" => "perl",
        "sh" | "bash" | "zsh" | "fish" => "bash",
        "ps1" => "powershell",
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => "xml",
        "css" => "css",
        "scss" | "sass" => "scss",
        "less" => "less",
        "json" => "json",
        "yml" | "yaml" => "yaml",
        "toml" => "toml",
        // The bundled highlighter has no INI lexer; TOML handles INI sections and key/value lines.
        "ini" => "toml",
        "sql" => "sql",
        "md" | "markdown" | "mdown" | "mkd" => "markdown",
        "dockerfile" => "dockerfile",
        "makefile" => "makefile",
        "cmake" => "cmake",
        _ => return None,
    })
}

fn bounded_source(source: &str) -> &str {
    if source.len() <= MAX_HIGHLIGHT_BYTES {
        return source;
    }
    let mut end = MAX_HIGHLIGHT_BYTES;
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    source[..end]
        .rfind('\n')
        .map_or("", |line_end| &source[..=line_end])
}
