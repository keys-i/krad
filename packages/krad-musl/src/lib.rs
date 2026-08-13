#![cfg_attr(target_arch = "wasm32", no_std)]

pub const SOURCE_DIRECTORY: &str = "cheerp-musl";
pub const SOURCE_REPOSITORY: &str = "https://github.com/leaningtech/cheerp-musl";
pub const SOURCE_REVISION: &str = "dd07ec8e7c52f8dc4351bf9b329df3b1d190470a";
pub const SOURCE_LICENSE: &str = "MIT";
pub const SOURCE_LICENSE_FILE: &str = "COPYRIGHT";
pub const SOURCE_FOCUS: &[&str] = &["arch", "include", "src", "tools"];

/// Copies `length` non-overlapping bytes.
///
/// # Safety
/// `destination` and `source` must be valid for `length` bytes and must not overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_memcpy(
    destination: *mut u8,
    source: *const u8,
    length: usize,
) -> *mut u8 {
    unsafe { core::ptr::copy_nonoverlapping(source, destination, length) };
    destination
}

/// Copies `length` bytes, including overlapping ranges.
///
/// # Safety
/// `destination` and `source` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_memmove(
    destination: *mut u8,
    source: *const u8,
    length: usize,
) -> *mut u8 {
    unsafe { core::ptr::copy(source, destination, length) };
    destination
}

/// Fills `length` bytes with `value`.
///
/// # Safety
/// `destination` must be valid for writes of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_memset(destination: *mut u8, value: u8, length: usize) -> *mut u8 {
    unsafe { core::ptr::write_bytes(destination, value, length) };
    destination
}

/// Compares two byte ranges.
///
/// # Safety
/// `left` and `right` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_memcmp(left: *const u8, right: *const u8, length: usize) -> i32 {
    for index in 0..length {
        let left = unsafe { *left.add(index) };
        let right = unsafe { *right.add(index) };
        if left != right {
            return i32::from(left) - i32::from(right);
        }
    }
    0
}

/// Returns the length of a NUL-terminated byte string.
///
/// # Safety
/// `value` must point to a readable NUL-terminated byte string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn krad_strlen(value: *const u8) -> usize {
    let mut length = 0;
    while unsafe { *value.add(length) } != 0 {
        length += 1;
    }
    length
}

#[cfg(all(target_arch = "wasm32", not(test)))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implements_the_bounded_memory_subset() {
        let source = *b"krad\0";
        let mut output = [0_u8; 5];
        unsafe {
            krad_memcpy(output.as_mut_ptr(), source.as_ptr(), source.len());
            assert_eq!(krad_strlen(output.as_ptr()), 4);
            assert_eq!(
                krad_memcmp(output.as_ptr(), source.as_ptr(), source.len()),
                0
            );
            krad_memmove(output.as_mut_ptr().add(1), output.as_ptr(), 4);
            assert_eq!(&output, b"kkrad");
            krad_memset(output.as_mut_ptr(), b'x', 2);
        }
        assert_eq!(&output, b"xxrad");
    }
}
