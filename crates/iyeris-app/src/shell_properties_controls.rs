//! Shared checksum choice metadata and Rune controls for the properties panel.

use crate::shell::BrowserState;
use iyeris_core::settings_v4::ChecksumAlgorithm;
use rune::tok::{self, Theme, type_};
use rune::{El, el, row, text};

const ALGORITHM_CHOICES: [(&str, &str, &str); 5] = [
    ("sha256", "SHA-256", "property-checksum-algo-sha256"),
    ("md5", "MD5", "property-checksum-algo-md5"),
    ("blake3", "BLAKE3", "property-checksum-algo-blake3"),
    ("sha512", "SHA-512", "property-checksum-algo-sha512"),
    ("crc32", "CRC32", "property-checksum-algo-crc32"),
];

pub(crate) fn algorithm_label(algorithm: &str) -> &'static str {
    ALGORITHM_CHOICES
        .iter()
        .find_map(|(value, label, _)| (*value == algorithm).then_some(*label))
        .unwrap_or("Checksum")
}

pub(crate) fn is_supported_algorithm(algorithm: &str) -> bool {
    ALGORITHM_CHOICES
        .iter()
        .any(|(value, _, _)| *value == algorithm)
}

pub(crate) fn algorithm_id(algorithm: ChecksumAlgorithm) -> &'static str {
    match algorithm {
        ChecksumAlgorithm::Sha256 => "sha256",
        ChecksumAlgorithm::Md5 => "md5",
        ChecksumAlgorithm::Blake3 => "blake3",
        ChecksumAlgorithm::Sha512 => "sha512",
        ChecksumAlgorithm::Crc32 => "crc32",
    }
}

pub(crate) fn algorithm_choices(state: &BrowserState, theme: &Theme) -> El {
    let mut choices = row()
        .key("property-checksum-algorithms")
        .role("group")
        .label("Checksum algorithm")
        .w_full()
        .h(32.0)
        .gap(5.0);
    for (algorithm, label, key) in ALGORITHM_CHOICES {
        let selected = state.properties.checksum_algorithm == algorithm;
        let foreground = if selected { theme.knob } else { theme.text };
        let fill = if selected {
            theme.indicator
        } else {
            theme.control_off
        };
        choices = choices.child(
            el().key(key)
                .role("button")
                .label(label)
                .focusable(true)
                .checked(selected)
                .h(28.0)
                .px(8.0)
                .radius(tok::radius::MD)
                .center()
                .fill(fill)
                .on_press(move |state: &mut BrowserState| {
                    state.properties.select_checksum_algorithm(algorithm);
                })
                .child(text(label).font(type_::LABEL).color(foreground)),
        );
    }
    choices
}
