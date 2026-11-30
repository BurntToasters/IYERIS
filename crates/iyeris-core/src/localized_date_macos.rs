#![allow(unsafe_code)]

use objc2_core_foundation::{
    kCFDateFormatterTimeZone, CFDateFormatter, CFDateFormatterStyle, CFLocale, CFRetained,
    CFString, CFStringBuiltInEncodings, CFStringEncoding, CFTimeZone, CFType,
};
use std::ffi::CStr;

const CF_UNIX_EPOCH_OFFSET_SECONDS: f64 = 978_307_200.0;

pub(super) struct Formatters {
    formatters: [CFRetained<CFDateFormatter>; 4],
}

impl Formatters {
    pub(super) fn new(locale: &str) -> Option<Self> {
        let locale_id = make_string(locale.replace('-', "_").as_bytes())?;
        let locale = CFLocale::new(None, Some(&locale_id))?;
        let timezone = CFTimeZone::with_time_interval_from_gmt(None, 0.0)?;
        let formatters = [
            make_formatter(&locale, &timezone, "yMMMd")?,
            make_formatter(&locale, &timezone, "yMd")?,
            make_formatter(&locale, &timezone, "yMdjms")?,
            make_formatter(&locale, &timezone, "EEEyMMMMdjmmss")?,
        ];
        Some(Self { formatters })
    }

    pub(super) fn format(&self, index: usize, milliseconds: i64) -> Option<String> {
        let formatter = self.formatters.get(index)?;
        let absolute_time = milliseconds as f64 / 1000.0 - CF_UNIX_EPOCH_OFFSET_SECONDS;
        let output = unsafe {
            CFDateFormatter::new_string_with_absolute_time(None, Some(formatter), absolute_time)?
        };
        string_to_string(&output)
    }
}

fn make_formatter(
    locale: &CFLocale,
    timezone: &CFTimeZone,
    skeleton: &str,
) -> Option<CFRetained<CFDateFormatter>> {
    let formatter = unsafe {
        CFDateFormatter::new(
            None,
            Some(locale),
            CFDateFormatterStyle::NoStyle,
            CFDateFormatterStyle::NoStyle,
        )?
    };
    let template = make_string(skeleton.as_bytes())?;
    let format = unsafe {
        CFDateFormatter::new_date_format_from_template(None, Some(&template), 0, Some(locale))?
    };
    unsafe { formatter.set_format(Some(&format)) };
    let timezone_key = unsafe { kCFDateFormatterTimeZone }?;
    let timezone_value: &CFType = timezone.as_ref();
    unsafe { formatter.set_property(Some(timezone_key), Some(timezone_value)) };
    Some(formatter)
}

fn make_string(value: &[u8]) -> Option<CFRetained<CFString>> {
    unsafe {
        CFString::with_bytes(
            None,
            value.as_ptr(),
            value.len() as isize,
            CFStringBuiltInEncodings::EncodingUTF8.0,
            false,
        )
    }
}

fn string_to_string(value: &CFString) -> Option<String> {
    let encoding: CFStringEncoding = CFStringBuiltInEncodings::EncodingUTF8.0;
    let capacity = CFString::maximum_size_for_encoding(value.length(), encoding).checked_add(1)?;
    let mut buffer = vec![0i8; usize::try_from(capacity).ok()?];
    if !unsafe { value.c_string(buffer.as_mut_ptr(), capacity, encoding) } {
        return None;
    }
    unsafe { CStr::from_ptr(buffer.as_ptr()) }
        .to_str()
        .ok()
        .map(str::to_owned)
}
