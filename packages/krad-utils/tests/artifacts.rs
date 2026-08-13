const ARTIFACTS: &[(&str, &[u8])] = &[
    ("krad-add", include_bytes!("../../../dist/krad-add.wasm")),
    (
        "krad-clang",
        include_bytes!("../../../dist/krad-clang.wasm"),
    ),
    ("krad-libs", include_bytes!("../../../dist/krad-libs.wasm")),
    ("krad-musl", include_bytes!("../../../dist/krad-musl.wasm")),
    (
        "krad-utils",
        include_bytes!("../../../dist/krad-utils.wasm"),
    ),
];

#[test]
fn ships_real_webassembly_artifacts() {
    for (name, bytes) in ARTIFACTS {
        assert!(bytes.starts_with(b"\0asm\x01\0\0\0"), "{name}");
    }
}
