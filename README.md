# krad

Krad is a Rust workspace that turns pinned local Cheerp research inputs into
real WebAssembly artifacts. It does not download a compiler or pretend to be a
new LLVM implementation.

The four packages have concrete jobs:

- `krad-clang`: a Rust driver that invokes one verified Cheerp `clang++` with a
  fixed `-O3 -target cheerp-wasm` ES-module build.
- `krad-musl`: an allocator-free `no_std` memory/string ABI subset.
- `krad-libs`: small Linux/FreeBSD errno, page, and guest-copy helpers over
  `krad-musl`.
- `krad-utils`: a `no_std` Wasm contract plus the Rust `krad` verification/build
  CLI.

Build from this checkout with the sibling `../research/cheerp-*` repositories:

```sh
cargo run -p krad-utils -- verify ../research
cargo run -p krad-utils -- build ../research dist
```

The second command verifies every source remote/revision/license, verifies the
local Cheerp 3.0 archive SHA-256, extracts it with `brotli` and `tar`, builds the
Rust workspace for `wasm32v1-none`, and compiles `examples/add.cpp` with the
real pinned compiler. It creates:

```text
dist/krad-clang.mjs
dist/krad-clang.wasm
dist/krad-libs.wasm
dist/krad-musl.wasm
dist/krad-utils.wasm
```

The generated Cheerp module is directly executable:

```sh
node --input-type=module -e \
  "import init from './dist/krad-clang.mjs'; const api=await init({absPath:'./dist/krad-clang.wasm'}); if(api.krad_add(20,22)!==42) process.exit(1)"
```

Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
and `cargo test --workspace` for the Rust boundary. The checked-in `dist/`
files are build products, not source-package placeholders.

Krad currently wraps Cheerp 3.0 rc.5 (embedded compiler revision
`29e4600563ed2153faf0221362ce4f0a5b93e1ce`). It does not yet build the full
Cheerp compiler from `cheerp-compiler`, provide a complete musl/sysroot, compile
inside a browser, boot Fedora/FreeBSD/Debian, or establish a performance or size
advantage over Cheerp. Those claims require separate comparable evidence.
