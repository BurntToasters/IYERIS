//! Typed draft and applied search filter state for the v4 shell.
//!
//! Draft controls do not affect running searches until Apply. Clear resets both
//! filter snapshots while the shell preserves the query and search scope.

use iyeris_core::settings_v4::SavedSearchFilters;
use rune::TextEdit;
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SearchFileType {
    #[default]
    Any,
    Folders,
    Images,
    Videos,
    Audio,
    Documents,
    Archives,
}

impl SearchFileType {
    pub(crate) const ALL: [Self; 7] = [
        Self::Any,
        Self::Folders,
        Self::Images,
        Self::Videos,
        Self::Audio,
        Self::Documents,
        Self::Archives,
    ];

    pub(crate) fn core_value(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Folders => Some("folder"),
            Self::Images => Some("image"),
            Self::Videos => Some("video"),
            Self::Audio => Some("audio"),
            Self::Documents => Some("document"),
            Self::Archives => Some("archive"),
        }
    }

    fn from_saved_value(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "all" | "any" => Some(Self::Any),
            "folder" | "folders" => Some(Self::Folders),
            "image" | "images" => Some(Self::Images),
            "video" | "videos" => Some(Self::Videos),
            "audio" => Some(Self::Audio),
            "document" | "documents" => Some(Self::Documents),
            "archive" | "archives" => Some(Self::Archives),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Any => "All Types",
            Self::Folders => "Folders",
            Self::Images => "Images",
            Self::Videos => "Videos",
            Self::Audio => "Audio",
            Self::Documents => "Documents",
            Self::Archives => "Archives",
        }
    }

    pub(crate) fn next(self) -> Self {
        let index = Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    pub(crate) fn previous(self) -> Self {
        let index = Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0);
        Self::ALL[(index + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchSizeUnit {
    Bytes,
    Kilobytes,
    Megabytes,
    Gigabytes,
}

impl SearchSizeUnit {
    pub(crate) const ALL: [Self; 4] = [
        Self::Bytes,
        Self::Kilobytes,
        Self::Megabytes,
        Self::Gigabytes,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Bytes => "B",
            Self::Kilobytes => "KB",
            Self::Megabytes => "MB",
            Self::Gigabytes => "GB",
        }
    }

    pub(crate) fn factor(self) -> u64 {
        match self {
            Self::Bytes => 1,
            Self::Kilobytes => 1024,
            Self::Megabytes => 1024 * 1024,
            Self::Gigabytes => 1024 * 1024 * 1024,
        }
    }

    pub(crate) fn next(self) -> Self {
        let index = Self::ALL.iter().position(|unit| *unit == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    pub(crate) fn previous(self) -> Self {
        let index = Self::ALL.iter().position(|unit| *unit == self).unwrap_or(0);
        Self::ALL[(index + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

pub(crate) struct SearchFilterDraft {
    pub(crate) file_type: SearchFileType,
    pub(crate) min_size_value: TextEdit,
    pub(crate) min_size_unit: SearchSizeUnit,
    pub(crate) max_size_value: TextEdit,
    pub(crate) max_size_unit: SearchSizeUnit,
    pub(crate) date_from: TextEdit,
    pub(crate) date_to: TextEdit,
}

impl Default for SearchFilterDraft {
    fn default() -> Self {
        Self {
            file_type: SearchFileType::Any,
            min_size_value: TextEdit::new(""),
            min_size_unit: SearchSizeUnit::Kilobytes,
            max_size_value: TextEdit::new(""),
            max_size_unit: SearchSizeUnit::Megabytes,
            date_from: TextEdit::new(""),
            date_to: TextEdit::new(""),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AppliedSearchFilters {
    pub(crate) file_type: Option<String>,
    pub(crate) min_size: Option<f64>,
    pub(crate) max_size: Option<f64>,
    pub(crate) date_from: Option<String>,
    pub(crate) date_to: Option<String>,
}

#[derive(Clone, Copy)]
struct SizeBound {
    requested_bytes: f64,
    integer_bytes: u64,
}

impl AppliedSearchFilters {
    pub(crate) fn to_core_payload(&self, regex: bool) -> Result<Option<Value>, &'static str> {
        let mut payload = Map::new();
        if let Some(file_type) = &self.file_type {
            payload.insert("fileType".to_owned(), Value::String(file_type.clone()));
        }
        if let Some(min_size) = self.min_size {
            payload.insert(
                "minSize".to_owned(),
                Value::from(integer_size_bound(min_size, true)?),
            );
        }
        if let Some(max_size) = self.max_size {
            payload.insert(
                "maxSize".to_owned(),
                Value::from(integer_size_bound(max_size, false)?),
            );
        }
        if let Some(date_from) = &self.date_from {
            payload.insert("dateFrom".to_owned(), Value::String(date_from.clone()));
        }
        if let Some(date_to) = &self.date_to {
            payload.insert("dateTo".to_owned(), Value::String(date_to.clone()));
        }
        if regex {
            payload.insert("regex".to_owned(), Value::Bool(true));
        }
        Ok((!payload.is_empty()).then_some(Value::Object(payload)))
    }

    fn active_advanced_count(&self) -> usize {
        usize::from(self.file_type.is_some())
            + usize::from(self.min_size.is_some())
            + usize::from(self.max_size.is_some())
            + usize::from(self.date_from.is_some())
            + usize::from(self.date_to.is_some())
    }
}

#[derive(Default)]
pub(crate) struct SearchFilterState {
    pub(crate) expanded: bool,
    pub(crate) draft: SearchFilterDraft,
    pub(crate) validation_error: Option<String>,
    pub(crate) validation_focus: Option<&'static str>,
    applied: AppliedSearchFilters,
}

impl SearchFilterState {
    pub(crate) fn applied(&self) -> &AppliedSearchFilters {
        &self.applied
    }

    pub(crate) fn active_count(&self, regex: bool, contents: bool) -> usize {
        self.applied.active_advanced_count() + usize::from(regex) + usize::from(contents)
    }

    pub(crate) fn checked_payload(&self, regex: bool) -> Result<Option<Value>, &'static str> {
        self.applied.to_core_payload(regex)
    }

    pub(crate) fn saved_filters(&self) -> Option<SavedSearchFilters> {
        (self.applied.active_advanced_count() > 0).then(|| SavedSearchFilters {
            file_type: self.applied.file_type.clone(),
            min_size: self.applied.min_size,
            max_size: self.applied.max_size,
            date_from: self.applied.date_from.clone(),
            date_to: self.applied.date_to.clone(),
        })
    }

    pub(crate) fn restore_saved(
        &mut self,
        saved: Option<&SavedSearchFilters>,
    ) -> Result<(), &'static str> {
        self.clear_validation();
        self.expanded = false;
        let applied = saved.map_or_else(AppliedSearchFilters::default, |filters| {
            AppliedSearchFilters {
                file_type: filters
                    .file_type
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| {
                        !value.is_empty()
                            && !matches!(value.to_ascii_lowercase().as_str(), "all" | "any")
                    })
                    .map(str::to_owned),
                min_size: filters.min_size,
                max_size: filters.max_size,
                date_from: filters.date_from.clone(),
                date_to: filters.date_to.clone(),
            }
        });

        let mut draft = SearchFilterDraft::default();
        if let Some(file_type) = applied.file_type.as_deref() {
            draft.file_type = SearchFileType::from_saved_value(file_type).unwrap_or_default();
        }
        if let Some(min_size) = applied.min_size {
            let (unit, value) = display_size_bound(min_size);
            draft.min_size_unit = unit;
            draft.min_size_value.text = value;
        }
        if let Some(max_size) = applied.max_size {
            let (unit, value) = display_size_bound(max_size);
            draft.max_size_unit = unit;
            draft.max_size_value.text = value;
        }
        if let Some(date_from) = applied.date_from.as_deref() {
            draft.date_from.text = date_from.to_owned();
        }
        if let Some(date_to) = applied.date_to.as_deref() {
            draft.date_to.text = date_to.to_owned();
        }
        self.draft = draft;
        self.applied = applied;
        validate_saved_filters(&self.applied)
    }

    pub(crate) fn apply_draft(&mut self) -> bool {
        self.clear_validation();
        let retained_extension = self
            .applied
            .file_type
            .as_deref()
            .filter(|value| SearchFileType::from_saved_value(value).is_none())
            .map(str::to_owned);
        match normalize_draft(&self.draft) {
            Ok(mut applied) => {
                if self.draft.file_type == SearchFileType::Any {
                    applied.file_type = retained_extension;
                }
                self.applied = applied;
                self.expanded = false;
                true
            }
            Err((message, focus)) => {
                self.validation_error = Some(message.to_owned());
                self.validation_focus = Some(focus);
                false
            }
        }
    }

    pub(crate) fn clear_validation(&mut self) {
        self.validation_error = None;
        self.validation_focus = None;
    }

    pub(crate) fn clear_all(&mut self) {
        self.expanded = false;
        self.draft = SearchFilterDraft::default();
        self.applied = AppliedSearchFilters::default();
        self.clear_validation();
    }
}

fn normalize_draft(
    draft: &SearchFilterDraft,
) -> Result<AppliedSearchFilters, (&'static str, &'static str)> {
    let min_size = parse_size_bound(&draft.min_size_value.text, draft.min_size_unit, true)
        .map_err(|()| {
            (
                "Min size must be a valid non-negative number.",
                "search-filter-size-min",
            )
        })?;
    let max_size = parse_size_bound(&draft.max_size_value.text, draft.max_size_unit, false)
        .map_err(|()| {
            (
                "Max size must be a valid non-negative number.",
                "search-filter-size-max",
            )
        })?;
    if min_size
        .zip(max_size)
        .is_some_and(|(min, max)| min.requested_bytes > max.requested_bytes)
    {
        return Err((
            "Min size cannot be greater than max size",
            "search-filter-size-min",
        ));
    }
    if min_size
        .zip(max_size)
        .is_some_and(|(min, max)| min.integer_bytes > max.integer_bytes)
    {
        return Err((
            "No file size can satisfy these limits",
            "search-filter-size-min",
        ));
    }

    let date_from = normalize_date(&draft.date_from.text, false).map_err(|()| {
        (
            "Start date must be a valid YYYY-MM-DD date.",
            "search-filter-date-from",
        )
    })?;
    let date_to = normalize_date(&draft.date_to.text, true).map_err(|()| {
        (
            "End date must be a valid YYYY-MM-DD date.",
            "search-filter-date-to",
        )
    })?;
    if date_from
        .as_deref()
        .zip(date_to.as_deref())
        .is_some_and(|(from, to)| from > to)
    {
        return Err((
            "Start date cannot be after end date",
            "search-filter-date-from",
        ));
    }

    Ok(AppliedSearchFilters {
        file_type: draft.file_type.core_value().map(str::to_owned),
        min_size: min_size.map(|bound| bound.requested_bytes),
        max_size: max_size.map(|bound| bound.requested_bytes),
        date_from,
        date_to,
    })
}

fn validate_saved_filters(filters: &AppliedSearchFilters) -> Result<(), &'static str> {
    let min_size = filters
        .min_size
        .map(|value| integer_size_bound(value, true))
        .transpose()?;
    let max_size = filters
        .max_size
        .map(|value| integer_size_bound(value, false))
        .transpose()?;
    if min_size.zip(max_size).is_some_and(|(min, max)| min > max) {
        return Err("This saved search has no file size that can satisfy its bounds.");
    }
    if let Some(date_from) = filters.date_from.as_deref()
        && !iyeris_core::search::is_valid_search_date(date_from, false)
    {
        return Err("This saved search has an invalid start date filter.");
    }
    if let Some(date_to) = filters.date_to.as_deref()
        && !iyeris_core::search::is_valid_search_date(date_to, true)
    {
        return Err("This saved search has an invalid end date filter.");
    }
    if filters
        .date_from
        .as_deref()
        .zip(filters.date_to.as_deref())
        .is_some_and(|(from, to)| from > to)
    {
        return Err("This saved search has a start date after its end date.");
    }
    Ok(())
}

fn integer_size_bound(value: f64, round_up: bool) -> Result<u64, &'static str> {
    if !value.is_finite() || value < 0.0 || value >= u64::MAX as f64 {
        return Err("This saved search has a size filter outside the supported range.");
    }
    let integer = if round_up {
        value.ceil()
    } else {
        value.floor()
    };
    if integer >= u64::MAX as f64 {
        return Err("This saved search has a size filter outside the supported range.");
    }
    Ok(integer as u64)
}

fn display_size_bound(bytes: f64) -> (SearchSizeUnit, String) {
    for unit in [
        SearchSizeUnit::Gigabytes,
        SearchSizeUnit::Megabytes,
        SearchSizeUnit::Kilobytes,
        SearchSizeUnit::Bytes,
    ] {
        let factor = unit.factor() as f64;
        if bytes < factor {
            continue;
        }
        let value = bytes / factor;
        if value.is_finite() && value * unit.factor() as f64 == bytes {
            return (unit, value.to_string());
        }
    }
    (SearchSizeUnit::Bytes, bytes.to_string())
}

fn parse_size_bound(
    raw: &str,
    unit: SearchSizeUnit,
    round_up: bool,
) -> Result<Option<SizeBound>, ()> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if !is_decimal(value) {
        return Err(());
    }
    let numeric = if value.starts_with('.') {
        format!("0{value}").parse::<f64>().map_err(|_| ())?
    } else {
        value.parse::<f64>().map_err(|_| ())?
    };
    let bytes = numeric * unit.factor() as f64;
    if !numeric.is_finite() || numeric < 0.0 || !bytes.is_finite() || bytes >= u64::MAX as f64 {
        return Err(());
    }
    let integer_bytes = if round_up {
        bytes.ceil()
    } else {
        bytes.floor()
    };
    Ok(Some(SizeBound {
        requested_bytes: bytes,
        integer_bytes: integer_bytes as u64,
    }))
}

fn is_decimal(value: &str) -> bool {
    let mut decimal_points = 0;
    let mut digits = 0;
    for byte in value.bytes() {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte == b'.' {
            decimal_points += 1;
            if decimal_points > 1 {
                return false;
            }
        } else {
            return false;
        }
    }
    digits > 0
}

fn normalize_date(raw: &str, end_of_day: bool) -> Result<Option<String>, ()> {
    let date = raw.trim();
    if date.is_empty() {
        return Ok(None);
    }
    if !iyeris_core::search::is_valid_search_date(date, end_of_day) {
        return Err(());
    }
    Ok(Some(date.to_owned()))
}
