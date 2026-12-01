# Display preferences: failure modes

Written before the consumers of these stored v3 settings were wired in v4. Each line is checked
by a case in `browser-display-preferences-cases.mjs`, or marked as not checkable headlessly.

1. The hidden-files status segment does not show while hidden items exist and its flag is on.
2. The hidden-files segment shows while Show Hidden Files is on, while its flag is off, or for the
   right pane's listing.
3. Pressing the hidden-files segment does not show hidden files, or the segment stays after.
4. Compact File Info leaves the grid tiles unchanged.
5. A folder icon style (Filled, Colored, Monochrome) draws the same folders as Outline.
6. Use System Font Size ignores the system text scale, or applies it while the setting is off.
7. Liquid Glass Mode leaves overlays (Settings, menus, dialogs) unchanged.
8. Liquid Glass Mode blurs while Reduce Transparency or High Contrast is on. Not checkable as
   pixel equality with the runner's minimum-difference check; covered by `liquid_glass_active`.
9. Navigation and file-operation animation durations of 0 still animate, or Reduce Motion is
   ignored. Not checkable headlessly: screenshots are taken after transitions settle.
