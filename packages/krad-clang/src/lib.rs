use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const SOURCE_DIRECTORY: &str = "cheerp-compiler";
pub const SOURCE_REPOSITORY: &str = "https://github.com/leaningtech/cheerp-compiler";
pub const SOURCE_REVISION: &str = "0596bd128750d43569d17d56e443a95066d3461f";
pub const SOURCE_LICENSE: &str = "Apache-2.0 WITH LLVM-exception";
pub const SOURCE_LICENSE_FILE: &str = "LICENSE.TXT";
pub const SOURCE_FOCUS: &[&str] = &[
    "llvm/include/llvm/Cheerp",
    "llvm/lib/CheerpUtils",
    "llvm/lib/CheerpWriter",
    "clang/test/Cheerp",
];
pub const BINARY_REVISION: &str = "29e4600563ed2153faf0221362ce4f0a5b93e1ce";

#[derive(Debug, Clone)]
pub struct Compiler {
    executable: PathBuf,
}

impl Compiler {
    pub fn new(executable: impl Into<PathBuf>) -> Result<Self, String> {
        let executable = executable.into();
        if !executable.is_file() {
            return Err(format!("compiler is not a file: {}", executable.display()));
        }
        Ok(Self { executable })
    }

    pub fn version(&self) -> Result<String, String> {
        let output = Command::new(&self.executable)
            .arg("--version")
            .output()
            .map_err(|error| format!("could not execute {}: {error}", self.executable.display()))?;
        if !output.status.success() {
            return Err(format!("{} --version failed", self.executable.display()));
        }
        String::from_utf8(output.stdout).map_err(|_| "compiler version is not UTF-8".to_owned())
    }

    pub fn compile(&self, source: &Path, javascript: &Path, wasm: &Path) -> Result<(), String> {
        if !source.is_file() {
            return Err(format!("source is not a file: {}", source.display()));
        }
        if javascript == wasm {
            return Err("JavaScript and WebAssembly outputs must differ".to_owned());
        }
        for output in [javascript, wasm] {
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
            }
            if output.exists() {
                fs::remove_file(output)
                    .map_err(|error| format!("could not replace {}: {error}", output.display()))?;
            }
        }
        let mut secondary = OsString::from("-cheerp-secondary-output-file=");
        secondary.push(wasm);
        let status = Command::new(&self.executable)
            .args(["-O3", "-target", "cheerp-wasm", "-cheerp-make-module=es6"])
            .arg(secondary)
            .arg(source)
            .arg("-o")
            .arg(javascript)
            .status()
            .map_err(|error| format!("could not execute {}: {error}", self.executable.display()))?;
        if !status.success() {
            return Err(format!("Cheerp compilation failed with {status}"));
        }
        if !javascript.is_file() {
            return Err("Cheerp did not create the JavaScript output".to_owned());
        }
        let header = fs::read(wasm)
            .map_err(|error| format!("could not read {}: {error}", wasm.display()))?;
        if !valid_wasm(&header) {
            return Err("Cheerp did not create a valid WebAssembly module".to_owned());
        }
        Ok(())
    }
}

pub fn valid_wasm(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\0asm\x01\0\0\0")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wasm_headers_and_compiler_paths() {
        assert!(valid_wasm(b"\0asm\x01\0\0\0"));
        assert!(!valid_wasm(b"not wasm"));
        assert!(Compiler::new("/definitely/missing/krad-clang").is_err());
    }
}
