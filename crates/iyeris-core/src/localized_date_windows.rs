#![allow(unsafe_code)]

use super::native_icu::{Formatters as IcuFormatters, Functions};
use libloading::Library;

pub(super) struct Formatters {
    inner: IcuFormatters,
    _library: Library,
}

impl Formatters {
    pub(super) fn new(locale: &str) -> Option<Self> {
        let system_library = unsafe {
            libloading::os::windows::Library::load_with_flags(
                "icu.dll",
                libloading::os::windows::LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .ok()?;
        let library: Library = system_library.into();
        let functions = Functions {
            open_generator: *symbol(&library, b"udatpg_open")?,
            close_generator: *symbol(&library, b"udatpg_close")?,
            get_best_pattern: *symbol(&library, b"udatpg_getBestPattern")?,
            open_formatter: *symbol(&library, b"udat_open")?,
            close_formatter: *symbol(&library, b"udat_close")?,
            format: *symbol(&library, b"udat_format")?,
        };
        Some(Self {
            inner: IcuFormatters::new(functions, locale)?,
            _library: library,
        })
    }

    pub(super) fn format(&self, index: usize, milliseconds: i64) -> Option<String> {
        self.inner.format(index, milliseconds)
    }
}

fn symbol<'library, T: Copy>(
    library: &'library Library,
    name: &[u8],
) -> Option<libloading::Symbol<'library, T>> {
    unsafe { library.get(name).ok() }
}
