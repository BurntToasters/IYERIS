//! Shared extension categories used by file display and search filtering.

const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "ico", "tiff", "tif", "avif", "jfif", "svg",
    "apng", "heic", "heif", "jxl", "jp2", "j2k", "jpf", "jpx", "jpm", "mj2", "tga", "dds", "psd",
    "psb", "icns", "cr2", "cr3", "crw", "nef", "nrw", "arw", "sr2", "srf", "srw", "dng", "orf",
    "rw2", "rw1", "rwl", "pef", "raf", "dcr", "kdc", "erf", "mrw", "x3f", "3fr", "iiq", "mef",
    "mos",
];

const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "webm", "mkv", "avi", "ogv", "ogm", "mpg", "mpeg", "mpe", "m1v", "m2v",
    "3gp", "3g2", "ts", "m2ts", "mts", "flv", "f4v", "wmv", "asf", "vob",
];

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "mp2", "mpa", "wav", "flac", "ogg", "oga", "opus", "m4a", "m4b", "m4r", "alac", "aac",
    "wma", "aiff", "aif", "aifc", "mka", "amr", "ac3", "eac3", "mid", "midi", "caf",
];

const DOCUMENT_EXTENSIONS: &[&str] = &[
    "pdf",
    "doc",
    "docx",
    "docm",
    "dot",
    "dotx",
    "dotm",
    "rtf",
    "odt",
    "xls",
    "xlsx",
    "xlsm",
    "xlt",
    "xltx",
    "xltm",
    "ods",
    "csv",
    "tsv",
    "ppt",
    "pptx",
    "pptm",
    "pps",
    "ppsx",
    "odp",
    "key",
    "js",
    "jsx",
    "ts",
    "tsx",
    "py",
    "pyc",
    "pyw",
    "java",
    "kt",
    "kts",
    "scala",
    "c",
    "cpp",
    "cc",
    "cxx",
    "h",
    "hpp",
    "cs",
    "php",
    "rb",
    "go",
    "rs",
    "swift",
    "r",
    "lua",
    "perl",
    "pl",
    "sh",
    "bash",
    "zsh",
    "fish",
    "ps1",
    "bat",
    "cmd",
    "html",
    "htm",
    "css",
    "scss",
    "sass",
    "less",
    "vue",
    "svelte",
    "json",
    "xml",
    "yml",
    "yaml",
    "toml",
    "ini",
    "conf",
    "config",
    "cfg",
    "env",
    "properties",
    "sql",
    "txt",
    "text",
    "md",
    "markdown",
    "log",
    "readme",
    "gitignore",
    "gitattributes",
    "editorconfig",
    "dockerfile",
    "dockerignore",
    "rst",
    "tex",
    "adoc",
    "asciidoc",
    "makefile",
    "cmake",
    "gradle",
    "maven",
];

const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "iso", "cab", "arj", "lzh", "wim", "tgz",
];

/// Matches one of the v3 search type choices or a legacy exact extension filter.
/// Category matching is case-insensitive and excludes directories except for `folder`.
pub fn matches_search_file_type(
    file_type: &str,
    is_directory: bool,
    is_file: bool,
    extension: &str,
) -> bool {
    let normalized = file_type
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if normalized.is_empty() || normalized == "all" || normalized == "any" {
        return true;
    }
    if matches!(normalized.as_str(), "folder" | "folders") {
        return is_directory;
    }
    if is_directory {
        return false;
    }

    let extension = extension.to_ascii_lowercase();
    let category = match normalized.as_str() {
        "image" | "images" => Some(IMAGE_EXTENSIONS),
        "video" | "videos" => Some(VIDEO_EXTENSIONS),
        "audio" => Some(AUDIO_EXTENSIONS),
        "document" | "documents" => Some(DOCUMENT_EXTENSIONS),
        "archive" | "archives" => Some(ARCHIVE_EXTENSIONS),
        _ => None,
    };
    match category {
        Some(extensions) => is_file && extensions.contains(&extension.as_str()),
        None => extension == normalized,
    }
}
