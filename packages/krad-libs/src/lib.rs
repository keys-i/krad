#![cfg_attr(target_arch = "wasm32", no_std)]

pub const SOURCE_DIRECTORY: &str = "cheerp-libs";
pub const SOURCE_REPOSITORY: &str = "https://github.com/leaningtech/cheerp-libs";
pub const SOURCE_REVISION: &str = "a578cfaa28bde51f1ae8b17980e6bf7727333be7";
pub const SOURCE_LICENSE: &str = "Apache-2.0 WITH LLVM-exception";
pub const SOURCE_LICENSE_FILE: &str = "LICENSE.TXT";
pub const SOURCE_FOCUS: &[&str] = &["system", "stdlibs", "wasm"];

pub const ABI_LINUX: u32 = 0;
pub const ABI_FREEBSD: u32 = 1;
pub const ERROR_NO_ENTRY: u32 = 1;
pub const ERROR_NO_MEMORY: u32 = 2;
pub const ERROR_INVALID: u32 = 3;
pub const ERROR_NOT_IMPLEMENTED: u32 = 4;

#[unsafe(no_mangle)]
pub extern "C" fn krad_errno(abi: u32, error: u32) -> u32 {
    match (abi, error) {
        (ABI_LINUX | ABI_FREEBSD, ERROR_NO_ENTRY) => 2,
        (ABI_LINUX | ABI_FREEBSD, ERROR_NO_MEMORY) => 12,
        (ABI_LINUX | ABI_FREEBSD, ERROR_INVALID) => 22,
        (ABI_LINUX, ERROR_NOT_IMPLEMENTED) => 38,
        (ABI_FREEBSD, ERROR_NOT_IMPLEMENTED) => 78,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn krad_page_align(value: u32) -> u32 {
    value.checked_add(4095).map_or(0, |value| value & !4095)
}

/// Copies guest bytes through the `krad-musl` memory primitive.
///
/// # Safety
/// `destination` and `source` must be valid for `length` non-overlapping bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_copy(
    destination: *mut u8,
    source: *const u8,
    length: usize,
) -> *mut u8 {
    unsafe { krad_musl::krad_memcpy(destination, source, length) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_abi_errors_and_pages() {
        assert_eq!(krad_errno(ABI_LINUX, ERROR_NOT_IMPLEMENTED), 38);
        assert_eq!(krad_errno(ABI_FREEBSD, ERROR_NOT_IMPLEMENTED), 78);
        assert_eq!(krad_errno(99, ERROR_INVALID), 0);
        assert_eq!(krad_page_align(4097), 8192);
        assert_eq!(krad_page_align(u32::MAX), 0);
    }
}
