use krad_clang::{Compiler, validate_wasm};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str = "Usage: krad <command> [paths] [--json]

Commands:
  build [out] [clang++]  Build four Rust Wasm crates and the C++ fixture
  help                   Show this help

Defaults: out=dist, clang++=clang++. The compiler must support the standard
wasm32-unknown-unknown target. Krad never downloads a compiler.";

const ARTIFACTS: [(&str, &str); 5] = [
    ("krad-add.wasm", "krad_add"),
    ("krad-clang.wasm", "krad_clang_abi"),
    ("krad-libs.wasm", "krad_errno"),
    ("krad-musl.wasm", "krad_memcmp"),
    ("krad-utils.wasm", "krad_wasm_version"),
];
const MARKER: &[u8] = b"krad-artifacts-v1\n";

#[derive(Debug, PartialEq)]
struct Artifact {
    name: &'static str,
    bytes: u64,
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

fn copy_artifact(source: &Path, destination: &Path, expected_export: &str) -> Result<(), String> {
    let bytes = fs::read(source)
        .map_err(|error| format!("could not read {}: {error}", source.display()))?;
    validate_wasm(&bytes, expected_export)
        .map_err(|error| format!("invalid {}: {error}", source.display()))?;
    fs::write(destination, &bytes)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    Ok(())
}

fn sidecar(out: &Path, suffix: &str) -> Result<PathBuf, String> {
    let name = out
        .file_name()
        .ok_or_else(|| "output must name a directory".to_owned())?;
    let mut sidecar = OsString::from(".");
    sidecar.push(name);
    sidecar.push(suffix);
    Ok(out.with_file_name(sidecar))
}

fn existing(path: &Path) -> Result<Option<fs::Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("could not inspect {}: {error}", path.display())),
    }
}

fn require_owned_directory(path: &Path) -> Result<(), String> {
    if !existing(path)?.is_some_and(|metadata| metadata.file_type().is_dir()) {
        return Err(format!(
            "refusing to replace non-directory output: {}",
            path.display()
        ));
    }
    let marker = path.join(".krad-artifacts");
    if !existing(&marker)?.is_some_and(|metadata| metadata.file_type().is_file())
        || !matches!(fs::read(marker), Ok(bytes) if bytes == MARKER)
    {
        return Err(format!(
            "refusing to replace unowned output directory: {}",
            path.display()
        ));
    }
    Ok(())
}

fn output_lock(out: &Path) -> Result<File, String> {
    let path = sidecar(out, ".krad-lock")?;
    if existing(&path)?.is_some_and(|metadata| !metadata.file_type().is_file()) {
        return Err(format!(
            "output lock is not a regular file: {}",
            path.display()
        ));
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    file.lock()
        .map_err(|error| format!("could not lock {}: {error}", path.display()))?;
    Ok(file)
}

fn remove_path(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn recover(staging: &Path, out: &Path) -> Result<(), String> {
    let backup = sidecar(out, ".krad-backup")?;
    if existing(&backup)?.is_some() {
        require_owned_directory(&backup)?;
        if existing(out)?.is_some() {
            require_owned_directory(out)?;
            remove_path(&backup)
                .map_err(|error| format!("could not remove {}: {error}", backup.display()))?;
        } else {
            fs::rename(&backup, out).map_err(|error| {
                format!(
                    "could not recover {} from {}: {error}",
                    out.display(),
                    backup.display()
                )
            })?;
        }
    } else if existing(out)?.is_some() {
        require_owned_directory(out)?;
    }
    if existing(staging)?.is_some() {
        return Err(format!(
            "refusing to remove pre-existing staging path: {}",
            staging.display()
        ));
    }
    Ok(())
}

fn publish(staging: &Path, out: &Path) -> Result<(), String> {
    let backup = sidecar(out, ".krad-backup")?;
    require_owned_directory(staging)?;
    if existing(&backup)?.is_some() {
        return Err(format!(
            "refusing to replace pre-existing backup: {}",
            backup.display()
        ));
    }
    if existing(out)?.is_some() {
        require_owned_directory(out)?;
        fs::rename(out, &backup)
            .map_err(|error| format!("could not stage {}: {error}", out.display()))?;
    }
    if let Err(error) = fs::rename(staging, out) {
        if backup.exists() {
            fs::rename(&backup, out).map_err(|rollback| {
                format!(
                    "could not publish {}: {error}; rollback failed: {rollback}",
                    out.display()
                )
            })?;
        }
        return Err(format!("could not publish {}: {error}", out.display()));
    }
    remove_path(&backup).map_err(|error| format!("could not remove {}: {error}", backup.display()))
}

fn build(out: &Path, compiler_path: &OsStr) -> Result<Vec<Artifact>, String> {
    let compiler = Compiler::new(compiler_path)?;
    let version = compiler.version()?;
    eprintln!("compiler {}", version.lines().next().unwrap_or_default());

    let parent = out
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
    let _lock = output_lock(out)?;
    let staging = sidecar(out, ".krad-staging")?;
    recover(&staging, out)?;

    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "could not find workspace root".to_owned())?;
    run(
        Command::new("cargo").current_dir(workspace).args([
            "build",
            "--locked",
            "--quiet",
            "--release",
            "--target-dir",
            "target",
            "--target",
            "wasm32v1-none",
            "--workspace",
            "--lib",
        ]),
        "Rust WebAssembly release build",
    )?;

    fs::create_dir(&staging)
        .map_err(|error| format!("could not create {}: {error}", staging.display()))?;
    let result = (|| {
        compiler.compile(
            &workspace.join("examples/add.cpp"),
            &staging.join("krad-add.wasm"),
        )?;
        let wasm_root = workspace.join("target/wasm32v1-none/release");
        for (source, (name, export)) in [
            "krad_clang.wasm",
            "krad_libs.wasm",
            "krad_musl.wasm",
            "krad_utils.wasm",
        ]
        .into_iter()
        .zip(ARTIFACTS.into_iter().skip(1))
        {
            copy_artifact(&wasm_root.join(source), &staging.join(name), export)?;
        }

        let artifacts = ARTIFACTS
            .into_iter()
            .map(|(name, export)| {
                let bytes = fs::read(staging.join(name))
                    .map_err(|error| format!("could not read {name}: {error}"))?;
                validate_wasm(&bytes, export)
                    .map_err(|error| format!("invalid {name}: {error}"))?;
                Ok(Artifact {
                    name,
                    bytes: bytes.len() as u64,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        fs::write(staging.join(".krad-artifacts"), MARKER)
            .map_err(|error| format!("could not mark {}: {error}", staging.display()))?;
        publish(&staging, out)?;
        Ok(artifacts)
    })();
    let _ = fs::remove_dir_all(staging);
    result
}

fn parse(
    arguments: impl Iterator<Item = OsString>,
) -> Result<(String, Vec<PathBuf>, bool), String> {
    let mut arguments = arguments;
    let command = arguments.next().unwrap_or_else(|| OsString::from("help"));
    let command = command
        .to_str()
        .ok_or_else(|| "command must be UTF-8".to_owned())?
        .to_owned();
    let mut paths = Vec::new();
    let mut json = false;
    for argument in arguments {
        if argument == "--json" {
            if json {
                return Err("--json can be specified once".to_owned());
            }
            json = true;
        } else if argument.to_string_lossy().starts_with('-') {
            return Err(format!("unknown option: {}", argument.to_string_lossy()));
        } else {
            paths.push(PathBuf::from(argument));
        }
    }
    Ok((command, paths, json))
}

fn execute() -> Result<(), String> {
    let (command, paths, json) = parse(env::args_os().skip(1))?;
    match command.as_str() {
        "help" | "-h" | "--help" => {
            if !paths.is_empty() || json {
                return Err("help takes no arguments or options".to_owned());
            }
            println!("{USAGE}");
        }
        "build" => {
            if paths.len() > 2 {
                return Err("build accepts at most two path arguments".to_owned());
            }
            let out = paths
                .first()
                .map_or_else(|| Path::new("dist"), PathBuf::as_path);
            let compiler = paths
                .get(1)
                .map_or_else(|| OsStr::new("clang++"), |path| path.as_os_str());
            let artifacts = build(out, compiler)?;
            if json {
                let values = artifacts
                    .iter()
                    .map(|artifact| {
                        format!(
                            "{{\"name\":\"{}\",\"bytes\":{}}}",
                            artifact.name, artifact.bytes
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                println!("[{values}]");
            } else {
                for artifact in artifacts {
                    println!("built {} {} bytes", artifact.name, artifact.bytes);
                }
            }
        }
        _ => return Err(format!("unknown command: {command}")),
    }
    Ok(())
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
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_paths_and_options() {
        let parsed = parse(
            ["build", "out", "clang++", "--json"]
                .into_iter()
                .map(OsString::from),
        )
        .unwrap();
        assert_eq!(
            parsed,
            (
                "build".to_owned(),
                vec!["out".into(), "clang++".into()],
                true
            )
        );
        assert!(parse(["build", "--bad"].into_iter().map(OsString::from)).is_err());
        assert!(
            parse(
                ["build", "--json", "--json"]
                    .into_iter()
                    .map(OsString::from)
            )
            .is_err()
        );
    }

    #[test]
    fn publishes_and_recovers_whole_directories() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("krad-publish-{}-{unique}", std::process::id()));
        let out = root.join("dist");
        let staging = sidecar(&out, ".krad-staging").unwrap();
        let backup = sidecar(&out, ".krad-backup").unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join(".krad-artifacts"), MARKER).unwrap();
        fs::write(out.join("old"), b"old").unwrap();
        fs::create_dir(&staging).unwrap();
        fs::write(staging.join(".krad-artifacts"), MARKER).unwrap();
        fs::write(staging.join("new"), b"new").unwrap();

        publish(&staging, &out).unwrap();
        assert!(!out.join("old").exists());
        assert_eq!(fs::read(out.join("new")).unwrap(), b"new");

        fs::rename(&out, &backup).unwrap();
        recover(&staging, &out).unwrap();
        assert_eq!(fs::read(out.join("new")).unwrap(), b"new");
        assert!(!backup.exists());

        let unowned = root.join("unowned");
        fs::create_dir(&unowned).unwrap();
        fs::write(unowned.join("keep"), b"keep").unwrap();
        assert!(require_owned_directory(&unowned).is_err());
        assert_eq!(fs::read(unowned.join("keep")).unwrap(), b"keep");
        let file = root.join("file");
        fs::write(&file, b"keep").unwrap();
        assert!(require_owned_directory(&file).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"keep");

        #[cfg(unix)]
        {
            let symlinked = root.join("symlinked");
            fs::create_dir(&symlinked).unwrap();
            fs::write(symlinked.join("keep"), b"keep").unwrap();
            std::os::unix::fs::symlink(
                out.join(".krad-artifacts"),
                symlinked.join(".krad-artifacts"),
            )
            .unwrap();
            assert!(require_owned_directory(&symlinked).is_err());
            assert_eq!(fs::read(symlinked.join("keep")).unwrap(), b"keep");
        }

        let held = output_lock(&out).unwrap();
        let contender = OpenOptions::new()
            .read(true)
            .write(true)
            .open(sidecar(&out, ".krad-lock").unwrap())
            .unwrap();
        assert!(matches!(
            contender.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(held);
        contender.try_lock().unwrap();
        drop(contender);

        let blocked = root.join("blocked");
        let blocked_staging = sidecar(&blocked, ".krad-staging").unwrap();
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join(".krad-artifacts"), MARKER).unwrap();
        fs::create_dir(&blocked_staging).unwrap();
        fs::write(blocked_staging.join("keep"), b"keep").unwrap();
        assert!(recover(&blocked_staging, &blocked).is_err());
        assert_eq!(fs::read(blocked_staging.join("keep")).unwrap(), b"keep");

        let backup = sidecar(&blocked, ".krad-backup").unwrap();
        fs::create_dir(&backup).unwrap();
        fs::write(backup.join("keep"), b"keep").unwrap();
        assert!(recover(&root.join("missing-staging"), &blocked).is_err());
        assert_eq!(fs::read(backup.join("keep")).unwrap(), b"keep");

        remove_path(&backup).unwrap();
        fs::create_dir(&backup).unwrap();
        fs::write(backup.join(".krad-artifacts"), MARKER).unwrap();
        fs::write(backup.join("old"), b"old").unwrap();
        recover(&root.join("missing-staging"), &blocked).unwrap();
        assert!(blocked.exists());
        assert!(!backup.exists());
        remove_path(&root).unwrap();
    }
}
