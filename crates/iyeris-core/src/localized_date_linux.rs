#![allow(unsafe_code)]

use libloading::Library;

use super::native_icu::{Formatters as IcuFormatters, Functions};

pub(super) struct Formatters {
    inner: IcuFormatters,
    _library: Library,
}

impl Formatters {
    pub(super) fn new(locale: &str) -> Option<Self> {
        let (library, functions) = load_icu()?;
        Some(Self {
            inner: IcuFormatters::new(functions, locale)?,
            _library: library,
        })
    }

    pub(super) fn format(&self, index: usize, milliseconds: i64) -> Option<String> {
        self.inner.format(index, milliseconds)
    }
}

fn load_icu() -> Option<(Library, Functions)> {
    for version in (40..=100).rev() {
        let path = format!("libicui18n.so.{version}");
        let Ok(library) = (unsafe { Library::new(path) }) else {
            continue;
        };
        let Some(functions) = load_functions(&library, version) else {
            continue;
        };
        return Some((library, functions));
    }
    if let Ok(library) = unsafe { Library::new("libicui18n.so") } {
        for version in (40..=100).rev() {
            if let Some(functions) = load_functions(&library, version) {
                return Some((library, functions));
            }
        }
    }
    None
}

fn load_functions(library: &Library, version: u32) -> Option<Functions> {
    Some(Functions {
        open_generator: *symbol(library, "udatpg_open", version)?,
        close_generator: *symbol(library, "udatpg_close", version)?,
        get_best_pattern: *symbol(library, "udatpg_getBestPattern", version)?,
        open_formatter: *symbol(library, "udat_open", version)?,
        close_formatter: *symbol(library, "udat_close", version)?,
        format: *symbol(library, "udat_format", version)?,
    })
}

fn symbol<'a, T: Copy>(
    library: &'a Library,
    name: &str,
    version: u32,
) -> Option<libloading::Symbol<'a, T>> {
    let versioned = format!("{name}_{version}");
    unsafe {
        library
            .get(versioned.as_bytes())
            .or_else(|_| library.get(name.as_bytes()))
            .ok()
    }
}
