# Third-Party Licenses

## Lucide Icons

IYERIS uses Lucide Icons created by the Lucide Contributors. The icons are licensed under the MIT License.

**Project:** Lucide Icons  
**Source:** https://github.com/lucide-icons/lucide  
**License:** MIT License  
**Copyright:** Copyright (c) Lucide Contributors

**License Text:**
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

---

## tray-icon

IYERIS uses `tray-icon` for the macOS status-area icon and Show/Quit menu.

**Project:** tray-icon 0.25.1
**Source:** https://github.com/tauri-apps/tray-icon
**License:** MIT OR Apache-2.0
**Copyright:** Copyright (c) 2022 Tauri Programme within The Commons Conservancy

The source distribution includes the MIT and Apache-2.0 license texts.

---

## sevenz-rust2

IYERIS uses the `sevenz-rust2` Rust crate for reading and writing 7z archives. The crate is a pure-Rust implementation; no 7-Zip executable or binary is bundled with IYERIS.

**Project:** sevenz-rust2
**Source:** https://github.com/hasenbanck/sevenz-rust2
**License:** Apache-2.0

---

## Hayro PDF Renderer and Embedded Assets

IYERIS v4's native PDF preview uses Hayro 0.9.0 with its default `embed-fonts` and `embed-cmaps`
features. Hayro and its Rust crates are available under Apache-2.0 OR MIT; the embedded Foxit
standard-font substitutes and Adobe CMap data carry the additional notices below.

**Project:** Hayro, hayro-font, and hayro-cmap
**Source:** https://github.com/LaurenzV/hayro
**Crate licenses:** Apache-2.0 OR MIT

The font assets were extracted from PDFium and are distributed under this BSD-style notice:

```text
Copyright 2014 PDFium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice,
  this list of conditions and the following disclaimer.
* Redistributions in binary form must reproduce the above copyright
  notice, this list of conditions and the following disclaimer in the
  documentation and/or other materials provided with the distribution.
* Neither the name of Google Inc. nor the names of its contributors may be
  used to endorse or promote products derived from this software without
  specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

The embedded Adobe CMap data carries this BSD-style notice:

```text
Copyright 1990-2023 Adobe. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice,
  this list of conditions and the following disclaimer.
* Redistributions in binary form must reproduce the above copyright
  notice, this list of conditions and the following disclaimer in the
  documentation and/or other materials provided with the distribution.
* Neither the name of Adobe nor the names of its contributors may be used to
  endorse or promote products derived from this software without specific
  prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

---

## GStreamer Rust Bindings and Linux Runtime

The Linux native media player uses the `gstreamer` and `gstreamer-app` Rust crates, version 0.25.2,
from the GStreamer Rust bindings project. The wrapper crates are available under MIT OR Apache-2.0,
at the user's option. The associated `gstreamer-sys` and `gstreamer-app-sys` crates are MIT-only.
Copyrights in the bindings are retained by their contributors; the project does not require
copyright assignment.

**Project:** GStreamer Rust bindings (`gstreamer`, `gstreamer-app`)
**Source:** https://gitlab.freedesktop.org/gstreamer/gstreamer-rs
**Crate licenses:** MIT OR Apache-2.0; sys crates: MIT
**Copyright:** GStreamer Rust bindings contributors

The Rust bindings do not distribute the native GStreamer libraries. On Linux, IYERIS links to the
host's GStreamer runtime and appsink library; these system libraries are not bundled by this app.
The GStreamer framework is LGPL-2.1-or-later. Runtime plugins are installed and loaded from the
host, are not bundled by IYERIS, and keep their own license terms. Some optional plugins depend on
GPL or proprietary libraries, so the effective license depends on which host plugins are installed.

**Runtime project:** GStreamer
**Source:** https://gstreamer.freedesktop.org/
**Runtime license:** LGPL-2.1-or-later
**Optional host plugins:** Not bundled; plugin and codec dependency licenses vary.

---

## Node.js Dependencies

See [licenses.json]
