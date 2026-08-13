#![cfg_attr(target_arch = "wasm32", no_std)]

pub const SOURCE_DIRECTORY: &str = "cheerp-utils";
pub const SOURCE_REPOSITORY: &str = "https://github.com/leaningtech/cheerp-utils";
pub const SOURCE_REVISION: &str = "4b95822b860d215d669374be98c1bc4425040e08";
pub const SOURCE_LICENSE: &str = "Apache-2.0 WITH LLVM-exception";
pub const SOURCE_LICENSE_FILE: &str = "LICENSE.TXT";
pub const SOURCE_FOCUS: &[&str] = &["scripts", "tools"];

#[unsafe(no_mangle)]
pub extern "C" fn krad_wasm_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn krad_is_wasm_header(word: u32) -> u32 {
    u32::from(word == 0x6d73_6100)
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
    fn identifies_the_binary_contract() {
        assert_eq!(krad_wasm_version(), 1);
        assert_eq!(krad_is_wasm_header(0x6d73_6100), 1);
        assert_eq!(krad_is_wasm_header(0), 0);
    }
}
