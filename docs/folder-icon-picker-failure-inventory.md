# Folder Icon Picker Failure Inventory

This inventory was recorded before adding picker fixtures or native picker code.

## Failure cases

- A normal directory or a valid directory symlink has no `Change Folder Icon` action, or a regular file, file symlink, broken symlink, or application bundle is offered as a folder-icon target. V3 exposes the action for directories except bundles; a directory link keeps its own path as the settings key.
- The chooser omits, duplicates, renames, or renders a generic substitute for one of v3's 43 named choices: `folder`, `folder-open`, `file-text`, `contact`, `archive`, `briefcase`, `star`, `sparkles`, `heart`, `lightbulb`, `gamepad-2`, `music`, `clapperboard`, `camera`, `video`, `library`, `book-open`, `pencil`, `laptop`, `monitor`, `home`, `building`, `wrench`, `settings`, `lock`, `unlock`, `package`, `inbox`, `upload`, `trash-2`, `cloud`, `globe`, `rocket`, `plane`, `car`, `bike`, `activity`, `trophy`, `apple`, `leaf`, `trees`, `sun`, and `palette`.
- The chooser does not show the current icon as selected, or a legacy emoji/codepoint value is not normalized to the corresponding named icon.
- Pointer activation saves a different icon than the focused option, fails to save, or closes the chooser while leaving a stale icon in the file row.
- Arrow/Home/End movement, Enter/Space activation, Escape/cancel, focus containment, or focus restoration fails; choices become unreachable in narrow or large-text layouts.
- The active context-menu target or pane is lost before opening the chooser, causing the choice to be applied to another directory.
- A saved icon is lost after restart, leaks to another directory with a similar name, a directory link changes its target's icon (or vice versa), or reset removes icons from unrelated folders instead of only the chosen folder.
- Unknown or malformed stored values render as a valid but misleading custom icon instead of the default folder glyph.
- High-contrast or dark/light themes make a choice invisible, and selected/unselected choices cannot be distinguished without color alone.
- A focused option's border uses a theme token with insufficient contrast against either the selected or unselected option fill, making keyboard focus invisible in high-contrast mode.
- Choosing or resetting an icon changes folder contents, metadata, permissions, or paths; this feature must only update the per-path settings map.

## Baseline evidence to capture

The isolated candidate currently deserializes and merges `folder_icons`, but has no native folder-icon picker action or rendering path. Capture the normal-directory, valid/broken/file symlink, bundle, selection, persistence, and filesystem cases against that binary before implementation. Reuse the existing native artifact format and keep screenshot evidence for the chooser and actual row glyphs. Symlink cases use a capability probe and skip only if the host denies creation.
