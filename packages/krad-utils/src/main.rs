use krad_clang::{BINARY_REVISION, Compiler};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const META_REVISION: &str = "cb562107a4429c8f55e1f35be25ad4debd5c4385";
const DARWIN_ARCHIVE_SHA256: &str =
    "9a98ebf6edfdc9c14d6b74af57eff35a938fbf1f220bb11c8f3cc2fa0677e7f8";
const LINUX_ARCHIVE_SHA256: &str =
    "a2cbead539dbb9f0a02c87508d5aea97a7056f0094b8182cfdddba8369be1ec8";
const USAGE: &str = "Usage: krad <command> [paths]

Commands:
  verify [research]                 Verify pinned source repositories and focused paths
  build [research] [out] [clang++]  Build Rust Wasm libraries and a Cheerp C++ module
  help                              Show this help

Defaults: research=../research, out=dist. Without clang++, build extracts the
pinned local Cheerp 3.0 archive with brotli and tar; it never downloads inputs.";

#[derive(Clone, Copy)]
struct Source {
    name: &'static str,
    directory: &'static str,
    repository: &'static str,
    revision: &'static str,
    license: &'static str,
    license_file: &'static str,
    focus: &'static [&'static str],
}

const SOURCES: &[Source] = &[
    Source {
        name: "krad-clang",
        directory: krad_clang::SOURCE_DIRECTORY,
        repository: krad_clang::SOURCE_REPOSITORY,
        revision: krad_clang::SOURCE_REVISION,
        license: krad_clang::SOURCE_LICENSE,
        license_file: krad_clang::SOURCE_LICENSE_FILE,
        focus: krad_clang::SOURCE_FOCUS,
    },
    Source {
        name: "krad-utils",
        directory: krad_utils::SOURCE_DIRECTORY,
        repository: krad_utils::SOURCE_REPOSITORY,
        revision: krad_utils::SOURCE_REVISION,
        license: krad_utils::SOURCE_LICENSE,
        license_file: krad_utils::SOURCE_LICENSE_FILE,
        focus: krad_utils::SOURCE_FOCUS,
    },
    Source {
        name: "krad-musl",
        directory: krad_musl::SOURCE_DIRECTORY,
        repository: krad_musl::SOURCE_REPOSITORY,
        revision: krad_musl::SOURCE_REVISION,
        license: krad_musl::SOURCE_LICENSE,
        license_file: krad_musl::SOURCE_LICENSE_FILE,
        focus: krad_musl::SOURCE_FOCUS,
    },
    Source {
        name: "krad-libs",
        directory: krad_libs::SOURCE_DIRECTORY,
        repository: krad_libs::SOURCE_REPOSITORY,
        revision: krad_libs::SOURCE_REVISION,
        license: krad_libs::SOURCE_LICENSE,
        license_file: krad_libs::SOURCE_LICENSE_FILE,
        focus: krad_libs::SOURCE_FOCUS,
    },
    Source {
        name: "cheerp-meta",
        directory: "cheerp-meta",
        repository: "https://github.com/leaningtech/cheerp-meta",
        revision: META_REVISION,
        license: "Apache-2.0 WITH LLVM-exception",
        license_file: "LICENSE",
        focus: &[
            "packages/cheerp-darwin-x64/cheerp.tar.br",
            "packages/cheerp-linux-x64/cheerp.tar.br",
            "packages/cheerp-win32-x64/cheerp.tar.br",
        ],
    },
];

fn git(directory: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(arguments)
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{}: git {} failed",
            directory.display(),
            arguments.join(" ")
        ));
    }
    String::from_utf8(output.stdout)
        .map(|value| value.trim().to_owned())
        .map_err(|_| "git output is not UTF-8".to_owned())
}

fn canonical(repository: &str) -> &str {
    repository
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
}

fn verify(root: &Path) -> Result<(), String> {
    for source in SOURCES {
        let directory = root.join(source.directory);
        if !directory.is_dir() {
            return Err(format!("{}: missing {}", source.name, directory.display()));
        }
        let revision = git(&directory, &["rev-parse", "HEAD"])?;
        if revision != source.revision {
            return Err(format!(
                "{}: expected {}, found {revision}",
                source.name, source.revision
            ));
        }
        let repository = git(&directory, &["remote", "get-url", "origin"])?;
        if canonical(&repository) != canonical(source.repository) {
            return Err(format!(
                "{}: expected {}, found {repository}",
                source.name, source.repository
            ));
        }
        for required in [source.license_file]
            .into_iter()
            .chain(source.focus.iter().copied())
        {
            if !directory.join(required).exists() {
                return Err(format!("{}: missing {required}", source.name));
            }
        }
        println!("ok {} {} {}", source.name, source.revision, source.license);
    }
    Ok(())
}

fn run(command: &mut Command, description: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("could not run {description}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{description} failed with {status}"))
    }
}

fn sha256(path: &Path) -> Result<String, String> {
    for (program, arguments) in [("shasum", &["-a", "256"][..]), ("sha256sum", &[][..])] {
        let output = match Command::new(program).args(arguments).arg(path).output() {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("could not run {program}: {error}")),
        };
        if !output.status.success() {
            continue;
        }
        let output = String::from_utf8(output.stdout)
            .map_err(|_| format!("{program} output is not UTF-8"))?;
        let digest = output.split_whitespace().next().unwrap_or_default();
        if digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(digest.to_ascii_lowercase());
        }
    }
    Err("sha256 requires shasum or sha256sum".to_owned())
}

fn archive(root: &Path) -> Result<(PathBuf, &'static str), String> {
    let (package, digest) = match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64" | "x86_64") => ("cheerp-darwin-x64", DARWIN_ARCHIVE_SHA256),
        ("linux", "x86_64") => ("cheerp-linux-x64", LINUX_ARCHIVE_SHA256),
        (os, arch) => {
            return Err(format!(
                "no pinned Cheerp binary for {os}/{arch}; pass clang++ explicitly"
            ));
        }
    };
    Ok((
        root.join("cheerp-meta/packages")
            .join(package)
            .join("cheerp.tar.br"),
        digest,
    ))
}

fn extract_compiler(root: &Path, workspace: &Path) -> Result<PathBuf, String> {
    let (archive, expected) = archive(root)?;
    let actual = sha256(&archive)?;
    if actual != expected {
        return Err(format!(
            "{}: expected SHA-256 {expected}, found {actual}",
            archive.display()
        ));
    }
    let installation = workspace.join("target/krad-cheerp-3.0.0-rc.5");
    let compiler = installation.join("cheerp/bin/clang++");
    if compiler.is_file() {
        return Ok(compiler);
    }
    if installation.exists() {
        return Err(format!(
            "incomplete compiler directory: {}; remove it and retry",
            installation.display()
        ));
    }
    let staging = workspace
        .join("target")
        .join(format!(".krad-cheerp-{}", std::process::id()));
    fs::create_dir_all(&staging)
        .map_err(|error| format!("could not create {}: {error}", staging.display()))?;
    let result = (|| {
        let mut decompressor = Command::new("brotli")
            .args(["-d", "-c"])
            .arg(&archive)
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("could not run brotli: {error}"))?;
        let input = decompressor
            .stdout
            .take()
            .ok_or_else(|| "could not read brotli output".to_owned())?;
        let unpacked = Command::new("tar")
            .args(["-xf", "-", "-C"])
            .arg(&staging)
            .stdin(input)
            .status()
            .map_err(|error| format!("could not run tar: {error}"))?;
        let decompressed = decompressor
            .wait()
            .map_err(|error| format!("could not wait for brotli: {error}"))?;
        if !decompressed.success() || !unpacked.success() {
            return Err("Cheerp archive extraction failed".to_owned());
        }
        if !staging.join("cheerp/bin/clang++").is_file() {
            return Err("Cheerp archive does not contain bin/clang++".to_owned());
        }
        fs::rename(&staging, &installation)
            .map_err(|error| format!("could not install {}: {error}", installation.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    Ok(compiler)
}

fn cargo(workspace: &Path, arguments: &[&str], description: &str) -> Result<(), String> {
    run(
        Command::new("cargo").current_dir(workspace).args(arguments),
        description,
    )
}

fn copy_artifact(source: &Path, destination: &Path) -> Result<u64, String> {
    let bytes = fs::read(source)
        .map_err(|error| format!("could not read {}: {error}", source.display()))?;
    if !krad_clang::valid_wasm(&bytes) {
        return Err(format!("not a WebAssembly module: {}", source.display()));
    }
    fs::write(destination, &bytes)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    Ok(bytes.len() as u64)
}

fn build(root: &Path, out: &Path, explicit_compiler: Option<&OsStr>) -> Result<(), String> {
    verify(root)?;
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "could not find workspace root".to_owned())?;
    cargo(
        workspace,
        &["build", "--workspace", "--release"],
        "host release build",
    )?;
    cargo(
        workspace,
        &[
            "build",
            "--release",
            "--target",
            "wasm32v1-none",
            "-p",
            "krad-musl",
            "-p",
            "krad-libs",
            "-p",
            "krad-utils",
            "--lib",
        ],
        "WebAssembly release build",
    )?;
    let compiler_path = explicit_compiler
        .map(PathBuf::from)
        .map_or_else(|| extract_compiler(root, workspace), Ok)?;
    let compiler = Compiler::new(&compiler_path)?;
    let version = compiler.version()?;
    if !version.contains("Cheerp 3.0") || !version.contains(BINARY_REVISION) {
        return Err(format!(
            "unexpected compiler version: {}",
            version.lines().next().unwrap_or_default()
        ));
    }
    fs::create_dir_all(out)
        .map_err(|error| format!("could not create {}: {error}", out.display()))?;
    let staging = workspace
        .join("target")
        .join(format!("krad-output-{}", std::process::id()));
    fs::create_dir_all(&staging)
        .map_err(|error| format!("could not create {}: {error}", staging.display()))?;
    let result = (|| {
        compiler.compile(
            &workspace.join("examples/add.cpp"),
            &staging.join("krad-clang.mjs"),
            &staging.join("krad-clang.wasm"),
        )?;
        let wasm_root = workspace.join("target/wasm32v1-none/release");
        for (source, name) in [
            (wasm_root.join("krad_musl.wasm"), "krad-musl.wasm"),
            (wasm_root.join("krad_libs.wasm"), "krad-libs.wasm"),
            (wasm_root.join("krad_utils.wasm"), "krad-utils.wasm"),
            (staging.join("krad-clang.wasm"), "krad-clang.wasm"),
        ] {
            let size = copy_artifact(&source, &out.join(name))?;
            println!("built {name} {size} bytes");
        }
        let javascript = fs::read(staging.join("krad-clang.mjs"))
            .map_err(|error| format!("could not read compiler output: {error}"))?;
        fs::write(out.join("krad-clang.mjs"), &javascript)
            .map_err(|error| format!("could not write compiler output: {error}"))?;
        println!("built krad-clang.mjs {} bytes", javascript.len());
        Ok(())
    })();
    let _ = fs::remove_dir_all(staging);
    result
}

fn paths(values: Vec<OsString>, maximum: usize, command: &str) -> Result<Vec<PathBuf>, String> {
    if values.len() > maximum {
        return Err(format!(
            "{command} accepts at most {maximum} path arguments"
        ));
    }
    Ok(values.into_iter().map(PathBuf::from).collect())
}

fn execute() -> Result<(), String> {
    let mut arguments = env::args_os().skip(1);
    let command = arguments.next().unwrap_or_else(|| OsString::from("help"));
    let command = command
        .to_str()
        .ok_or_else(|| "command must be UTF-8".to_owned())?;
    let values = arguments.collect::<Vec<_>>();
    match command {
        "help" | "-h" | "--help" => {
            if !values.is_empty() {
                return Err("help takes no arguments".to_owned());
            }
            println!("{USAGE}");
            Ok(())
        }
        "verify" => {
            let paths = paths(values, 1, "verify")?;
            verify(
                paths
                    .first()
                    .map_or_else(|| Path::new("../research"), PathBuf::as_path),
            )
        }
        "build" => {
            let paths = paths(values, 3, "build")?;
            let root = paths
                .first()
                .map_or_else(|| Path::new("../research"), PathBuf::as_path);
            let out = paths
                .get(1)
                .map_or_else(|| Path::new("dist"), PathBuf::as_path);
            build(root, out, paths.get(2).map(|path| path.as_os_str()))
        }
        _ => Err(format!("unknown command: {command}")),
    }
}

fn main() {
    if let Err(error) = execute() {
        eprintln!("krad: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_repository_urls() {
        assert_eq!(
            canonical("https://example.test/repo.git/"),
            "https://example.test/repo"
        );
    }

    #[test]
    fn rejects_excess_paths() {
        assert!(paths(vec!["a".into(), "b".into()], 1, "verify").is_err());
    }
}
