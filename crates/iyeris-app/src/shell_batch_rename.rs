//! Bounded state, preview generation, and validation for renaming multiple siblings.
//!
//! Failure modes include losing the primary item, accepting an empty or invalid name,
//! overwriting an existing sibling, accepting an invalid regex, dropping manual row edits
//! during re-preview, changing files before every target is validated, or committing without
//! an undoable core operation. The browser fixture family exercises each case against real
//! files and checks their bytes after apply and undo.

use std::collections::HashSet;
use std::path::Path;

use iyeris_core::directory::FileItem;
use regex::{Captures, Regex};
use rune::TextEdit;

pub(crate) const MAX_BATCH_RENAME_ITEMS: usize = 100;
const MAX_REGEX_PATTERN_CHARS: usize = 500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BatchRenameMode {
    FindReplace,
    Sequential,
    Extension,
}

pub(crate) struct BatchRenameEntry {
    pub(crate) old_path: String,
    pub(crate) old_name: String,
    pub(crate) new_name: TextEdit,
    manual_override: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BatchRenameRules {
    mode: BatchRenameMode,
    find_pattern: String,
    replacement: String,
    use_regex: bool,
    sequential_pattern: String,
    sequential_start: String,
    new_extension: String,
}

pub(crate) struct BatchRenameState {
    pub(crate) parent_path: String,
    pub(crate) entries: Vec<BatchRenameEntry>,
    pub(crate) mode: BatchRenameMode,
    pub(crate) find_pattern: TextEdit,
    pub(crate) replacement: TextEdit,
    pub(crate) use_regex: bool,
    pub(crate) sequential_pattern: TextEdit,
    pub(crate) sequential_start: TextEdit,
    pub(crate) new_extension: TextEdit,
    last_preview_rules: BatchRenameRules,
    existing_names: HashSet<String>,
}

impl BatchRenameState {
    pub(crate) fn new(
        parent_path: String,
        entries: Vec<(String, String)>,
        listing: &[FileItem],
    ) -> Result<Self, String> {
        if entries.len() < 2 {
            return Err("Select at least two sibling items to batch rename".into());
        }
        if entries.len() > MAX_BATCH_RENAME_ITEMS {
            return Err(format!(
                "Batch rename supports up to {MAX_BATCH_RENAME_ITEMS} items"
            ));
        }
        if entries.iter().any(|(path, _)| {
            Path::new(path)
                .parent()
                .is_none_or(|parent| parent != Path::new(&parent_path))
        }) {
            return Err("Batch rename only supports sibling items".into());
        }
        let selected_paths = entries
            .iter()
            .map(|(path, _)| path.as_str())
            .collect::<HashSet<_>>();
        let existing_names = listing
            .iter()
            .filter(|item| !selected_paths.contains(item.path.as_str()))
            .map(|item| name_key(&item.name))
            .collect();
        let mut state = Self {
            parent_path,
            entries: entries
                .into_iter()
                .map(|(old_path, old_name)| BatchRenameEntry {
                    old_path,
                    new_name: TextEdit::new(old_name.clone()),
                    manual_override: false,
                    old_name,
                })
                .collect(),
            mode: BatchRenameMode::FindReplace,
            find_pattern: TextEdit::new(""),
            replacement: TextEdit::new(""),
            use_regex: false,
            sequential_pattern: TextEdit::new("File_{N}"),
            sequential_start: TextEdit::new("1"),
            new_extension: TextEdit::new(""),
            last_preview_rules: BatchRenameRules {
                mode: BatchRenameMode::FindReplace,
                find_pattern: String::new(),
                replacement: String::new(),
                use_regex: false,
                sequential_pattern: "File_{N}".into(),
                sequential_start: "1".into(),
                new_extension: String::new(),
            },
            existing_names,
        };
        state.last_preview_rules = state.rule_snapshot();
        Ok(state)
    }

    pub(crate) fn set_mode(&mut self, mode: BatchRenameMode) {
        self.mode = mode;
        self.preview_rules();
    }

    pub(crate) fn toggle_regex(&mut self) {
        self.use_regex = !self.use_regex;
        self.preview_rules();
    }

    /// Regenerate all rows owned by a rule in one pass. User-edited rows remain intact.
    pub(crate) fn preview_rules(&mut self) {
        let rules = self.rule_snapshot();
        let generated = match self.generated_names() {
            Ok(generated) => generated,
            Err(_) => return,
        };
        for (entry, generated_name) in self.entries.iter_mut().zip(generated) {
            if !entry.manual_override {
                entry.new_name.replace_text(generated_name);
            }
        }
        self.last_preview_rules = rules;
    }

    pub(crate) fn mark_entry_manually_edited(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.manual_override = true;
        }
    }

    pub(crate) fn validation_error(&self) -> Option<String> {
        if let Err(error) = self.generated_names() {
            return Some(error);
        }
        if self.rule_snapshot() != self.last_preview_rules {
            return Some("Preview the current rename rule before applying".into());
        }

        let mut target_names = HashSet::with_capacity(self.entries.len());
        let mut changed_any = false;
        for entry in &self.entries {
            let name = entry.new_name.text.trim();
            if name.is_empty() {
                return Some("Name cannot be empty".into());
            }
            if name == "."
                || name == ".."
                || name.contains('/')
                || name.contains('\\')
                || name.contains('\0')
            {
                return Some("Name must be a single file or folder name".into());
            }
            if name.len() > 255 {
                return Some("Name is too long (max 255 characters)".into());
            }
            if !target_names.insert(name_key(name)) {
                return Some("Duplicate new names are not allowed".into());
            }
            if self.existing_names.contains(&name_key(name)) {
                return Some("A sibling with that name already exists".into());
            }
            changed_any |= name != entry.old_name;
        }
        if !changed_any {
            return Some("No names would change".into());
        }
        None
    }

    pub(crate) fn renames(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let new_name = entry.new_name.text.trim();
                (new_name != entry.old_name).then(|| (entry.old_path.clone(), new_name.to_owned()))
            })
            .collect()
    }

    fn rule_snapshot(&self) -> BatchRenameRules {
        BatchRenameRules {
            mode: self.mode,
            find_pattern: self.find_pattern.text.clone(),
            replacement: self.replacement.text.clone(),
            use_regex: self.use_regex,
            sequential_pattern: self.sequential_pattern.text.clone(),
            sequential_start: self.sequential_start.text.clone(),
            new_extension: self.new_extension.text.clone(),
        }
    }

    fn generated_names(&self) -> Result<Vec<String>, String> {
        match self.mode {
            BatchRenameMode::FindReplace => self.find_replace_names(),
            BatchRenameMode::Sequential => self.sequential_names(),
            BatchRenameMode::Extension => Ok(self.extension_names()),
        }
    }

    fn find_replace_names(&self) -> Result<Vec<String>, String> {
        let find = self.find_pattern.text.as_str();
        let replacement = self.replacement.text.as_str();
        if find.is_empty() {
            return Ok(self
                .entries
                .iter()
                .map(|entry| entry.old_name.clone())
                .collect());
        }
        if self.use_regex {
            if find.chars().count() > MAX_REGEX_PATTERN_CHARS {
                return Err(format!(
                    "Regex pattern is too long (max {MAX_REGEX_PATTERN_CHARS} characters)"
                ));
            }
            let regex = Regex::new(find)
                .map_err(|error| format!("Invalid regex or unsupported syntax: {error}"))?;
            Ok(self
                .entries
                .iter()
                .map(|entry| javascript_replace_all(&regex, &entry.old_name, replacement))
                .collect())
        } else {
            Ok(self
                .entries
                .iter()
                .map(|entry| entry.old_name.replace(find, replacement))
                .collect())
        }
    }

    fn sequential_names(&self) -> Result<Vec<String>, String> {
        let pattern = if self.sequential_pattern.text.is_empty() {
            "File_{N}"
        } else {
            self.sequential_pattern.text.as_str()
        };
        let start = self
            .sequential_start
            .text
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|number| *number != 0)
            .unwrap_or(1);
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let number = start
                    .checked_add(index as i64)
                    .ok_or_else(|| "Sequential number is too large".to_owned())?;
                let numbered = pattern.replace("{N}", &number.to_string());
                Ok(format!("{}{}", numbered, file_extension(&entry.old_name)))
            })
            .collect()
    }

    fn extension_names(&self) -> Vec<String> {
        let extension = self.new_extension.text.as_str();
        if extension.is_empty() {
            return self
                .entries
                .iter()
                .map(|entry| entry.old_name.clone())
                .collect();
        }
        let extension = if extension.starts_with('.') {
            extension.to_owned()
        } else {
            format!(".{extension}")
        };
        self.entries
            .iter()
            .map(|entry| {
                let old_extension = file_extension(&entry.old_name);
                let base = entry
                    .old_name
                    .strip_suffix(old_extension)
                    .unwrap_or(&entry.old_name);
                format!("{base}{extension}")
            })
            .collect()
    }
}

/// Apply JavaScript's global `String.replace(RegExp, replacement)` substitution tokens.
/// Rust regex rejects JavaScript-only constructs during compilation; valid patterns that
/// compile use these replacement rules instead of Rust's `$0`/`${name}` dialect.
fn javascript_replace_all(regex: &Regex, input: &str, replacement: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut last_match_end = 0;
    let has_named_captures = regex.capture_names().any(|name| name.is_some());
    for captures in regex.captures_iter(input) {
        let Some(found) = captures.get(0) else {
            continue;
        };
        output.push_str(&input[last_match_end..found.start()]);
        append_javascript_replacement(
            &mut output,
            &captures,
            input,
            replacement,
            has_named_captures,
        );
        last_match_end = found.end();
    }
    output.push_str(&input[last_match_end..]);
    output
}

fn append_javascript_replacement(
    output: &mut String,
    captures: &Captures<'_>,
    input: &str,
    replacement: &str,
    has_named_captures: bool,
) {
    let Some(found) = captures.get(0) else {
        return;
    };
    let bytes = replacement.as_bytes();
    let mut cursor = 0;
    let mut literal_start = 0;
    while cursor < bytes.len() {
        if bytes[cursor] != b'$' {
            let character = replacement[cursor..]
                .chars()
                .next()
                .expect("cursor is at a UTF-8 boundary");
            cursor += character.len_utf8();
            continue;
        }
        output.push_str(&replacement[literal_start..cursor]);
        if cursor + 1 >= bytes.len() {
            output.push('$');
            cursor += 1;
            literal_start = cursor;
            break;
        }
        match bytes[cursor + 1] {
            b'$' => {
                output.push('$');
                cursor += 2;
            }
            b'&' => {
                output.push_str(found.as_str());
                cursor += 2;
            }
            b'`' => {
                output.push_str(&input[..found.start()]);
                cursor += 2;
            }
            b'\'' => {
                output.push_str(&input[found.end()..]);
                cursor += 2;
            }
            b'<' if has_named_captures => {
                if let Some(relative_end) = replacement[cursor + 2..].find('>') {
                    let end = cursor + 2 + relative_end;
                    let name = &replacement[cursor + 2..end];
                    if let Some(capture) = captures.name(name) {
                        output.push_str(capture.as_str());
                    }
                    cursor = end + 1;
                } else {
                    output.push('$');
                    cursor += 1;
                }
            }
            digit @ b'0'..=b'9' => {
                let first = usize::from(digit - b'0');
                let capture_count = captures.len().saturating_sub(1);
                let second_digit = bytes.get(cursor + 2).copied();
                let two_digit = second_digit
                    .filter(u8::is_ascii_digit)
                    .map(|second| first * 10 + usize::from(second - b'0'));
                if let Some(index) = two_digit.filter(|index| *index > 0 && *index <= capture_count)
                {
                    if let Some(capture) = captures.get(index) {
                        output.push_str(capture.as_str());
                    }
                    cursor += 3;
                } else if first > 0 && first <= capture_count {
                    if let Some(capture) = captures.get(first) {
                        output.push_str(capture.as_str());
                    }
                    cursor += 2;
                } else {
                    output.push('$');
                    cursor += 1;
                }
            }
            _ => {
                output.push('$');
                cursor += 1;
            }
        }
        literal_start = cursor;
    }
    output.push_str(&replacement[literal_start..]);
}

/// Match Node's `path.extname` behavior used by the v3 preview for basename-only names.
fn file_extension(name: &str) -> &str {
    if name == "." || name == ".." {
        return "";
    }
    let Some(dot) = name.rfind('.') else {
        return "";
    };
    if dot == 0 { "" } else { &name[dot..] }
}

fn name_key(name: &str) -> String {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        name.to_lowercase()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        name.to_owned()
    }
}
