//! Cached operating-system date patterns for locale-specific file metadata.

#[derive(Clone, Copy)]
#[repr(usize)]
pub enum DatePattern {
    ShortMonthDate,
    NumericDate,
    DefaultDateTime,
    PropertiesDateTime,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[path = "localized_date_icu.rs"]
mod native_icu;

#[cfg(target_os = "linux")]
#[path = "localized_date_linux.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "localized_date_macos.rs"]
mod native;
#[cfg(target_os = "windows")]
#[path = "localized_date_windows.rs"]
mod native;
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod native {
    pub(super) struct Formatters;

    impl Formatters {
        pub(super) fn new(_: &str) -> Option<Self> {
            None
        }

        pub(super) fn format(&self, _: usize, _: i64) -> Option<String> {
            None
        }
    }
}

/// Reuses the platform's generated date patterns for a locale.
pub struct DateFormatters(native::Formatters);

impl DateFormatters {
    /// Creates four cached patterns, returning `None` when platform formatting is unavailable.
    pub fn new(locale: &str) -> Option<Self> {
        native::Formatters::new(locale).map(Self)
    }

    /// Formats local wall-clock fields encoded as UTC milliseconds since the Unix epoch.
    pub fn format(&self, pattern: DatePattern, milliseconds: i64) -> Option<String> {
        self.0.format(pattern as usize, milliseconds)
    }
}
