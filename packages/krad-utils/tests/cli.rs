use std::process::Command;

#[test]
fn reports_help_and_rejects_invalid_commands() {
    let binary = env!("CARGO_BIN_EXE_krad");
    let help = Command::new(binary).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: krad"));

    let invalid = Command::new(binary).arg("unknown").output().unwrap();
    assert!(!invalid.status.success());
    assert_eq!(
        String::from_utf8_lossy(&invalid.stderr),
        "krad: unknown command: unknown\n"
    );

    let missing = Command::new(binary)
        .args(["verify", "/definitely/missing/krad-research"])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("krad-clang: missing"));
}
