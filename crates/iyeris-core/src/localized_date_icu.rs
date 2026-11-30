use std::ffi::CString;
use std::ptr;

type IcuHandle = *mut *mut std::ffi::c_void;

#[derive(Clone, Copy)]
pub(super) struct Functions {
    pub(super) open_generator: unsafe extern "C" fn(*const std::ffi::c_char, *mut i32) -> IcuHandle,
    pub(super) close_generator: unsafe extern "C" fn(IcuHandle),
    pub(super) get_best_pattern:
        unsafe extern "C" fn(IcuHandle, *const u16, i32, *mut u16, i32, *mut i32) -> i32,
    pub(super) open_formatter: unsafe extern "C" fn(
        i32,
        i32,
        *const std::ffi::c_char,
        *const u16,
        i32,
        *const u16,
        i32,
        *mut i32,
    ) -> IcuHandle,
    pub(super) close_formatter: unsafe extern "C" fn(IcuHandle),
    pub(super) format: unsafe extern "C" fn(
        *const *const std::ffi::c_void,
        f64,
        *mut u16,
        i32,
        *mut std::ffi::c_void,
        *mut i32,
    ) -> i32,
}

struct DateFormatter {
    handle: IcuHandle,
    close: unsafe extern "C" fn(IcuHandle),
}

impl Drop for DateFormatter {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.close)(self.handle) };
        }
    }
}

pub(super) struct Formatters {
    functions: Functions,
    formatters: Vec<DateFormatter>,
}

impl Formatters {
    pub(super) fn new(functions: Functions, locale: &str) -> Option<Self> {
        let locale = CString::new(locale.replace('-', "_")).ok()?;
        let mut status = 0;
        let generator = unsafe { (functions.open_generator)(locale.as_ptr(), &mut status) };
        if generator.is_null() || status > 0 {
            return None;
        }
        let _generator = DateFormatter {
            handle: generator,
            close: functions.close_generator,
        };
        let mut formatters = Vec::with_capacity(4);
        for skeleton in ["yMMMd", "yMd", "yMdjms", "EEEyMMMMdjmmss"] {
            formatters.push(create_formatter(functions, generator, &locale, skeleton)?);
        }
        Some(Self {
            functions,
            formatters,
        })
    }

    pub(super) fn format(&self, index: usize, milliseconds: i64) -> Option<String> {
        let formatter = self.formatters.get(index)?;
        let mut result = [0u16; 256];
        let mut status = 0;
        let length = unsafe {
            (self.functions.format)(
                formatter
                    .handle
                    .cast::<*const std::ffi::c_void>()
                    .cast_const(),
                milliseconds as f64,
                result.as_mut_ptr(),
                result.len() as i32,
                ptr::null_mut(),
                &mut status,
            )
        };
        if status > 0 || length < 0 || length as usize > result.len() {
            return None;
        }
        String::from_utf16(&result[..length as usize]).ok()
    }
}

fn create_formatter(
    functions: Functions,
    generator: IcuHandle,
    locale: &CString,
    skeleton: &str,
) -> Option<DateFormatter> {
    let skeleton = skeleton.encode_utf16().collect::<Vec<_>>();
    let mut pattern = [0u16; 512];
    let mut status = 0;
    let length = unsafe {
        (functions.get_best_pattern)(
            generator,
            skeleton.as_ptr(),
            skeleton.len() as i32,
            pattern.as_mut_ptr(),
            pattern.len() as i32,
            &mut status,
        )
    };
    if status > 0 || length < 0 || length as usize > pattern.len() {
        return None;
    }
    let timezone = "Etc/UTC".encode_utf16().collect::<Vec<_>>();
    status = 0;
    let handle = unsafe {
        (functions.open_formatter)(
            -2,
            -2,
            locale.as_ptr(),
            timezone.as_ptr(),
            timezone.len() as i32,
            pattern.as_ptr(),
            length,
            &mut status,
        )
    };
    if handle.is_null() || status > 0 {
        return None;
    }
    Some(DateFormatter {
        handle,
        close: functions.close_formatter,
    })
}
