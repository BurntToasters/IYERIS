# Browser file presentation failure inventory

Written before the preference fixtures and product changes, as required by the workspace
instructions.

## Modified dates

- A row shows a UTC timestamp instead of the v3 short date in the configured local time zone.
- English month names, U.S. field order, or a fixed 12/24-hour clock leak into another system
  locale; all four visible date surfaces must match v3 `Intl.DateTimeFormat` for one instant.
- `Intl.DateTimeFormat` and the platform ICU differ only in a no-break space before AM/PM; the
  assertion normalizes U+00A0 and U+202F to U+0020 while preserving all date fields and punctuation.
- A localized short month is obtained by replacing a standalone month name in a full date, which
  fails for context-sensitive forms such as Polish `grudnia` → `gru` or Finnish numeric fallback.
- A timestamp near midnight is assigned to the wrong local calendar day or year.
- The platform pattern backend is unavailable or a generated formatter fails to build or format, so fallback output is empty, malformed, or uses the wrong local day.
- The main List view, secondary pane, or hover/property detail loses its required level of detail.
- Date sorting uses the displayed string or local date instead of the original modified timestamp.
- Updating date presentation changes metadata or file bytes.

## File extensions

- Hiding extensions has no visible effect, or only works in List while Grid, Columns, or the right pane still show them.
- The code removes more than the final suffix from a multi-part name, strips a leading-dot name, or changes a dotted directory name.
- Showing extensions again does not restore the original display name.
- A hidden display suffix is used as the path, context-menu target, selection identity, or rename source.
- A rename dialog starts from the shortened display label, or the fixture file is changed by a cancel action.
- The setting fails to persist across restart or overwrites an unrelated preference.

## File checkboxes

- Enabling the setting does not show a real selection mark for each selected regular file in List and Grid, or shows marks for unselected files.
- A checkbox action selects the wrong item, loses an existing selection, or changes the active pane.
- Disabling the setting clears or changes the selected paths instead of hiding the marks.
- The control is missing from Settings, reports the wrong checked state, or fails to persist across restart.
- Keyboard selection and selection state differ from the checkmarks after a view switch or restart.

## Shared fixture and evidence failures

- Fixture setup follows a link, changes a source file's bytes, or writes outside the private root.
- A screenshot or accessibility tree exists but does not establish the rendered date, suffix, checkbox visibility, or selection-to-mark mapping.
- A case passes by checking a setting value alone without exercising the rendered row and normal file action path.
