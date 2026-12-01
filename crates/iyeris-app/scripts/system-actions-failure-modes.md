# Settings system actions: failure modes

Written before the implementation of `shell::system_actions`, `iyeris_core::autostart`,
`iyeris_core::updater` and `shell_settings::system`. Each line is checked by a case in
`browser-system-actions-cases.mjs` or recorded there as not checkable headlessly.

1. A fixture run opens Finder, a browser, an installer, or restarts elevated instead of reporting
   what it would open.
2. A slow action (dialog, disk, network) blocks the frame, so the panel stops responding.
3. A second press starts a duplicate job while the first runs.
4. Cancelling a Save or Open dialog reports an error or changes the status line.
5. Export writes a file that import cannot read back, or import drops unrelated settings.
6. Import accepts a file that is not a settings object, or reports success for a file with no
   known setting.
7. Import of a missing file fails silently.
8. Clearing the thumbnail cache leaves the size label stale.
9. Start on Login writes to the real home in fixtures, writes an entry without `--minimized`, or
   leaves the entry behind when turned off.
10. The login item status shows "on" for an entry that launches another executable.
11. Minimize to Tray, Disable Hardware Acceleration, Automatic Update Checks or Dangerous Options
    do not persist across a restart.
12. The update check reaches the network in fixtures.
13. The beta channel reads the stable manifest, or the stable channel reads the beta one.
14. A newer version is not offered, an equal version is offered, or the Download button shows
    when there is nothing to download.
15. A store-managed install (Flatpak, Mac App Store, Microsoft Store, MSI) offers a self-update.
    Not checkable headlessly: detection reads the host install; covered by `StoreInstall::message`
    matching v3's strings.
16. A tampered package installs: signatures are verified with the v3 minisign key before
    install. Not checkable headlessly until a signed fixture package exists.
17. Restart as Administrator runs without confirmation, or Cancel still restarts.
18. Restart as Administrator shows while Dangerous Options is off.
19. Native integration status is read from the real home in fixtures, or Install and Uninstall
    are both enabled.
20. Export Diagnostics writes nothing, or writes outside the chosen path.
21. About links open the wrong address.
22. Licenses do not open when no third-party license list ships with the build, or Close leaves
    the panel open.
23. Search does not find Start on Login, Minimize to Tray or Automatic Update Checks.
