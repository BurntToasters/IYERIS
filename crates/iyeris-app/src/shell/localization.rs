//! Cached local date formatters with deterministic ICU4X fallback.

use icu_calendar::Iso;
use icu_datetime::DateTimeFormatter;
use icu_datetime::fieldsets::{YMD, YMDET, YMDT};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::{TimePrecision, YearStyle};
use icu_locale::Locale;
use iyeris_core::localized_date::{DateFormatters as NativeFormatters, DatePattern};
use jiff::ZonedDateTime;

struct FallbackFormatters {
    short_date: DateTimeFormatter<YMD>,
    date_only: DateTimeFormatter<YMD>,
    default_datetime: DateTimeFormatter<YMDT>,
    properties_datetime: DateTimeFormatter<YMDET>,
}

impl FallbackFormatters {
    fn for_locale(locale: Locale) -> Option<Self> {
        Some(Self {
            short_date: DateTimeFormatter::try_new(
                locale.clone().into(),
                YMD::medium().with_year_style(YearStyle::Full),
            )
            .ok()?,
            date_only: DateTimeFormatter::try_new(
                locale.clone().into(),
                YMD::short().with_year_style(YearStyle::Full),
            )
            .ok()?,
            default_datetime: DateTimeFormatter::try_new(
                locale.clone().into(),
                YMDT::short()
                    .with_year_style(YearStyle::Full)
                    .with_time_precision(TimePrecision::Second),
            )
            .ok()?,
            properties_datetime: DateTimeFormatter::try_new(
                locale.into(),
                YMDET::long()
                    .with_year_style(YearStyle::Full)
                    .with_time_precision(TimePrecision::Second),
            )
            .ok()?,
        })
    }
}

struct LocalDateFormatters {
    native: Option<NativeFormatters>,
    fallback: FallbackFormatters,
}

impl LocalDateFormatters {
    fn format(
        &self,
        formatter: DatePattern,
        milliseconds: Option<i64>,
        datetime: &DateTime<Iso>,
    ) -> String {
        milliseconds
            .and_then(|milliseconds| {
                self.native
                    .as_ref()
                    .and_then(|native| native.format(formatter, milliseconds))
            })
            .unwrap_or_else(|| self.format_fallback(formatter, datetime))
    }

    fn format_fallback(&self, formatter: DatePattern, datetime: &DateTime<Iso>) -> String {
        match formatter {
            DatePattern::ShortMonthDate => self.fallback.short_date.format(datetime).to_string(),
            DatePattern::NumericDate => self.fallback.date_only.format(datetime).to_string(),
            DatePattern::DefaultDateTime => {
                self.fallback.default_datetime.format(datetime).to_string()
            }
            DatePattern::PropertiesDateTime => self
                .fallback
                .properties_datetime
                .format(datetime)
                .to_string(),
        }
    }
}

fn locale_from_tag(tag: &str) -> Option<Locale> {
    let tag = tag.trim().split(['.', '@']).next()?.replace('_', "-");
    Locale::try_from_str(&tag).ok()
}

fn create_formatters() -> Option<LocalDateFormatters> {
    let fixture_locale = std::env::var("IYERIS_FIXTURE_LOCALE")
        .ok()
        .and_then(|tag| locale_from_tag(&tag));
    let locale = fixture_locale
        .or_else(|| sys_locale::get_locale().and_then(|tag| locale_from_tag(&tag)))
        .unwrap_or(Locale::UNKNOWN);
    let locale_id = locale.to_string();
    let use_fallback =
        std::env::var("IYERIS_FIXTURE_FORCE_DATE_FORMAT_FALLBACK").is_ok_and(|value| value == "1");
    Some(LocalDateFormatters {
        native: (!use_fallback)
            .then(|| NativeFormatters::new(&locale_id))
            .flatten(),
        fallback: FallbackFormatters::for_locale(locale.clone())
            .or_else(|| FallbackFormatters::for_locale(Locale::UNKNOWN))?,
    })
}

thread_local! {
    static FORMATTERS: Option<LocalDateFormatters> = create_formatters();
}

fn with_formatters<R>(
    format: impl FnOnce(&LocalDateFormatters) -> R,
    fallback: impl FnOnce() -> R,
) -> R {
    FORMATTERS.with(|formatters| match formatters {
        Some(formatters) => format(formatters),
        None => fallback(),
    })
}

fn local_datetime(milliseconds: f64) -> Option<(DateTime<Iso>, ZonedDateTime)> {
    if !milliseconds.is_finite() {
        return None;
    }
    let timestamp = jiff::Timestamp::from_millisecond(milliseconds as i64).ok()?;
    let zoned = timestamp.to_zoned_datetime(jiff::tz::TimeZone::system());
    let date =
        Date::try_new_iso(zoned.year() as i32, zoned.month() as u8, zoned.day() as u8).ok()?;
    let time = Time::try_new(
        zoned.hour() as u8,
        zoned.minute() as u8,
        zoned.second() as u8,
        0,
    )
    .ok()?;
    Some((DateTime { date, time }, zoned))
}

fn local_wall_clock_millis(date: &ZonedDateTime) -> Option<i64> {
    date.datetime()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .ok()
        .map(|utc| utc.timestamp().as_millisecond())
}

fn iso_date(date: &ZonedDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month() as u8,
        date.day()
    )
}

fn iso_datetime(date: &ZonedDateTime) -> String {
    format!(
        "{} {:02}:{:02}:{:02}",
        iso_date(date),
        date.hour(),
        date.minute(),
        date.second()
    )
}

pub(crate) fn format_short_date(milliseconds: f64) -> String {
    let Some((datetime, zoned)) = local_datetime(milliseconds) else {
        return "Unavailable".to_owned();
    };
    with_formatters(
        |formatters| {
            formatters.format(
                DatePattern::ShortMonthDate,
                local_wall_clock_millis(&zoned),
                &datetime,
            )
        },
        || iso_date(&zoned),
    )
}

pub(crate) fn format_date_only(milliseconds: f64) -> String {
    let Some((datetime, zoned)) = local_datetime(milliseconds) else {
        return "Unavailable".to_owned();
    };
    with_formatters(
        |formatters| {
            formatters.format(
                DatePattern::NumericDate,
                local_wall_clock_millis(&zoned),
                &datetime,
            )
        },
        || iso_date(&zoned),
    )
}

pub(crate) fn format_default_datetime(milliseconds: f64) -> String {
    let Some((datetime, zoned)) = local_datetime(milliseconds) else {
        return "Unavailable".to_owned();
    };
    with_formatters(
        |formatters| {
            formatters.format(
                DatePattern::DefaultDateTime,
                local_wall_clock_millis(&zoned),
                &datetime,
            )
        },
        || iso_datetime(&zoned),
    )
}

pub(crate) fn format_properties_datetime(milliseconds: f64) -> String {
    let Some((datetime, zoned)) = local_datetime(milliseconds) else {
        return "Unavailable".to_owned();
    };
    with_formatters(
        |formatters| {
            formatters.format(
                DatePattern::PropertiesDateTime,
                local_wall_clock_millis(&zoned),
                &datetime,
            )
        },
        || iso_datetime(&zoned),
    )
}
