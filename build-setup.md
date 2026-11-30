# This document is a quick list of prequsites to build IYERIS for Windows, MacOS, and Linux.

## Windows

- **Version:** Windows 10 x64 or later.
- **Terminal:** Powershell 7.5.4 or later.
  - This is required due to the use of unix-like commands on windows.
- **NodeJS:** Node.js `^24.22.1 || >=26.13.0` (tested on `v26.13.0` LTS): [https://nodejs.org/en/download](https://nodejs.org/en/download)

---

## MacOS

- **Version:** MacOS Sonoma or later.
- **XCode Developer Tools:** `xcode-select --install`.
- **Homebrew:** [https://brew.sh](https://brew.sh).
- **Terminal:** Integrated terminal (or any 3rd party terminal) running ZSH.
- **NodeJS:** Node.js `^24.22.1 || >=26.13.0` (tested on `v26.13.0` LTS): [https://nodejs.org/en/download](https://nodejs.org/en/download)

---

## Linux

- **Version:** _Note: Some linux distros like debian and fedora require the use of the _:native build flag, meaning the user MUST install ruby and instal the fpm gem.\* (Tested Distros)
  - Ubuntu `24.04` or later.
  - Debian `13` or later.
  - Fedora `43` or later.
- **Required** packages:
  - **Build essentials:** `build-essential` (Ubuntu/Debian) or `make`, `gcc`, `g++` (Fedora)
  - **All packages:** `RPM`, `DEB`, `DPKG`, `dpkg-dev`, `Ruby`, `GPG/GnuPG`, `flatpak-builder`, `fakeroot`, `git`
  - **Native v4 media build:** `libgstreamer1.0-dev` and `libgstreamer-plugins-base1.0-dev` (Ubuntu/Debian), or `gstreamer1-devel` and `gstreamer1-plugins-base-devel` (Fedora); these provide the GStreamer and appsink development interfaces used by Rune's Linux media path.
  - **Flatpak:** (configured with [Flathub](https://flathub.org/en/setup)):
  - **Required Flatpak runtimes:** `org.freedesktop.Platform`, `org.freedesktop.Sdk` (check [run.rosie.iyeris.yml](run.rosie.iyeris.yml) for specific versions)
- **Native v4 media runtime:** the current Linux player dynamically links `libgstreamer1.0-0` and `libgstreamer-plugins-base1.0-0`. Playback formats depend on system GStreamer plugins; install `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`, and `gstreamer1.0-libav` for common container, audio sink, and codec support. Other codecs may require `gstreamer1.0-plugins-bad` or `gstreamer1.0-plugins-ugly`. These optional codec plugins are supplied by the host and are not bundled by this native preview prototype. Missing playbin, appsink, audio sink, or decoder plugins are shown as a preview error.
- **Terminal:** Integrated terminal (or any 3rd party terminal) running Bash or ZSH.
- **NodeJS:** Node.js `^24.22.1 || >=26.13.0` (tested on `v26.13.0` LTS): [https://nodejs.org/en/download](https://nodejs.org/en/download)

## Localized file dates

The browser's Modified column and date details ask the platform formatter to generate patterns
from the requested date fields. macOS uses Core Foundation templates, Windows loads its combined
system ICU C API from System32 on Windows 10 version 1903 or later, and Linux loads the system ICU
i18n library at runtime when present. The Windows loader does not initialize COM. Linux does not
need ICU headers or link-time development packages to build. If system ICU is unavailable, the app
uses its embedded ICU4X patterns; if an ICU4X formatter cannot be created, it falls back to an ISO
date or datetime string. `objc2-core-foundation` is a target-specific binding dependency; Linux
and Windows use the already locked `libloading` crate for optional runtime discovery.

---

- **Windows ICU runtime:** the formatter loads `System32\icu.dll` from Windows 10 version 1903
  or later, without initializing COM. Earlier Windows versions use ICU4X fallback formatting; no
  ICU redistributable is bundled.
- **Linux ICU runtime:** optional `libicui18n.so` supplied by the distribution; no ICU library is
  bundled.
- **macOS formatter:** supplied by Core Foundation; no extra runtime library is required.

## Extra

- **GIT - Delete local non-remote branches:**
  - Safe: `npm run gitprune`
  - Dry run: `npm run gitprune:dry`
  - Force delete unmerged local-only branches: `npm run gitprune:force`

## Release Smoke

- Full local release smoke: `npm run test:all`
