#![cfg_attr(target_arch = "wasm32", no_std)]

#[unsafe(no_mangle)]
pub extern "C" fn krad_clang_abi() -> u32 {
    1
}

#[cfg(not(target_arch = "wasm32"))]
mod host {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use wasmparser::{Encoding, ExternalKind, Parser, Payload, validate};

    pub fn validate_wasm(bytes: &[u8], expected_export: &str) -> Result<(), String> {
        validate(bytes).map_err(|error| format!("invalid WebAssembly: {error}"))?;
        let mut found = false;
        for payload in Parser::new(0).parse_all(bytes) {
            match payload.map_err(|error| format!("invalid WebAssembly: {error}"))? {
                Payload::Version { encoding, .. } if encoding != Encoding::Module => {
                    return Err("WebAssembly components are not supported".to_owned());
                }
                Payload::ImportSection(section) if section.count() != 0 => {
                    return Err("WebAssembly imports are not supported".to_owned());
                }
                Payload::ExportSection(section) => {
                    for export in section {
                        let export = export
                            .map_err(|error| format!("invalid WebAssembly export: {error}"))?;
                        found |=
                            export.name == expected_export && export.kind == ExternalKind::Func;
                    }
                }
                _ => {}
            }
        }
        found
            .then_some(())
            .ok_or_else(|| format!("missing function export: {expected_export}"))
    }

    #[derive(Debug, Clone)]
    pub struct Compiler {
        executable: PathBuf,
    }

    impl Compiler {
        pub fn new(executable: impl Into<PathBuf>) -> Result<Self, String> {
            let executable = executable.into();
            if executable.as_os_str().is_empty() {
                return Err("compiler path cannot be empty".to_owned());
            }
            Ok(Self { executable })
        }

        pub fn version(&self) -> Result<String, String> {
            let output = Command::new(&self.executable)
                .arg("--version")
                .output()
                .map_err(|error| {
                    format!("could not execute {}: {error}", self.executable.display())
                })?;
            if !output.status.success() {
                return Err(format!("{} --version failed", self.executable.display()));
            }
            let version = String::from_utf8(output.stdout)
                .map_err(|_| "compiler version is not UTF-8".to_owned())?;
            if !version.contains("clang version") {
                return Err("compiler is not LLVM/Clang".to_owned());
            }
            Ok(version)
        }

        pub fn compile(&self, source: &Path, output: &Path) -> Result<(), String> {
            if source == output {
                return Err("source and output paths must differ".to_owned());
            }
            if !source.is_file() {
                return Err(format!("source is not a file: {}", source.display()));
            }
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
            }
            let status = Command::new(&self.executable)
                .args([
                    "--target=wasm32-unknown-unknown",
                    "-O3",
                    "-fno-exceptions",
                    "-fno-rtti",
                    "-nostdlib",
                    "-Wl,--no-entry",
                    "-Wl,--export=krad_add",
                    "-Wl,--strip-all",
                ])
                .arg(source)
                .arg("-o")
                .arg(output)
                .status()
                .map_err(|error| {
                    format!("could not execute {}: {error}", self.executable.display())
                })?;
            if !status.success() {
                return Err(format!(
                    "LLVM/Clang WebAssembly compilation failed with {status}"
                ));
            }
            let bytes = fs::read(output)
                .map_err(|error| format!("could not read {}: {error}", output.display()))?;
            validate_wasm(&bytes, "krad_add")?;
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use host::{Compiler, validate_wasm};

#[cfg(all(target_arch = "wasm32", not(test)))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn validates_the_compiler_contract() {
        const IMPORT: &[u8] = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x07\x01\x01m\x01f\0\0";
        let module = include_bytes!("../../../dist/krad-add.wasm");

        assert_eq!(krad_clang_abi(), 1);
        assert!(validate_wasm(module, "krad_add").is_ok());
        assert!(validate_wasm(module, "missing").is_err());
        assert!(validate_wasm(IMPORT, "f").is_err());
        assert!(validate_wasm(b"not wasm", "krad_add").is_err());
        assert!(Compiler::new("").is_err());
        assert!(
            Compiler::new("clang++")
                .unwrap()
                .compile(Path::new("same"), Path::new("same"))
                .is_err()
        );
    }
}
