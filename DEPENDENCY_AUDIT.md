# Audit des dépendances

K. Zip 0.1.1. Produit par `scripts/licences.mjs` ; les licences sont bloquées par `cargo deny check`.

- 516 bibliothèques Rust livrées, dont 51 choisies directement ; 13 paquets npm livrés.
- Licences à réciprocité : cssparser (MPL-2.0), cssparser-macros (MPL-2.0), dtoa-short (MPL-2.0), option-ext (MPL-2.0), selectors (MPL-2.0). Utilisées sans modification.
- Aucune licence GPL, LGPL ou UnRAR imposée.

## Choix directs

| Bibliothèque | Version | Licence |
|---|---|---|
| [ar](https://github.com/mdsteele/rust-ar) | 0.9.0 | MIT |
| [axum](https://github.com/tokio-rs/axum) | 0.8.9 | MIT |
| [blake3](https://github.com/BLAKE3-team/BLAKE3) | 1.8.9 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| [brotli](https://github.com/dropbox/rust-brotli) | 9.1.6 | BSD-3-Clause AND MIT |
| [bytemuck](https://github.com/Lokathor/bytemuck) | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| [bzip2](https://github.com/trifectatechfoundation/bzip2-rs) | 0.6.1 | MIT OR Apache-2.0 |
| [cab](https://github.com/mdsteele/rust-cab) | 0.6.0 | MIT |
| [chrono](https://github.com/chronotope/chrono) | 0.4.46 | MIT OR Apache-2.0 |
| [clap](https://github.com/clap-rs/clap) | 4.6.10 | MIT OR Apache-2.0 |
| [cpio](https://github.com/jcreekmore/cpio-rs) | 0.5.0 | MIT |
| [ctrlc](https://github.com/Detegr/rust-ctrlc.git) | 3.5.4 | MIT OR Apache-2.0 |
| [delharc](https://github.com/royaltm/rust-delharc) | 0.8.0 | MIT OR Apache-2.0 |
| [flate2](https://github.com/rust-lang/flate2-rs) | 1.2.0 | MIT OR Apache-2.0 |
| [fs4](https://github.com/al8n/fs4) | 1.1.1 | MIT OR Apache-2.0 |
| [futures-util](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [getrandom](https://github.com/rust-random/getrandom) | 0.3.4 | MIT OR Apache-2.0 |
| [getrandom](https://github.com/rust-random/getrandom) | 0.4.4 | MIT OR Apache-2.0 |
| [globset](https://github.com/BurntSushi/ripgrep/tree/master/crates/globset) | 0.4.22 | Unlicense OR MIT |
| [hadris-iso](https://github.com/hxyulin/hadris) | 2.5.0 | MIT |
| [infer](https://github.com/bojand/infer) | 0.22.0 | MIT |
| [js-sys](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) | 0.3.108 | MIT OR Apache-2.0 |
| [lz4_flex](https://github.com/pseitz/lz4_flex) | 0.14.2 | MIT |
| [lz4_flex](https://github.com/pseitz/lz4_flex) | 1.0.1 | MIT |
| [lzma-rust2](https://github.com/hasenbanck/lzma-rust2/) | 0.26.1 | Apache-2.0 |
| [lzma-rust2](https://github.com/hasenbanck/lzma-rust2/) | 0.27.0 | Apache-2.0 |
| [rars](https://github.com/bitplane/rars) | 0.13.6 | Apache-2.0 |
| [rayon](https://github.com/rayon-rs/rayon) | 1.12.0 | MIT OR Apache-2.0 |
| [rpassword](https://github.com/conradkleinespel/rpassword) | 7.5.5 | Apache-2.0 |
| [ruzstd](https://github.com/KillingSpark/zstd-rs) | 0.9.1 | MIT |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | MIT OR Apache-2.0 |
| [sevenz-rust2](https://github.com/hasenbanck/sevenz-rust) | 0.30.0 | Apache-2.0 |
| [sha2](https://github.com/RustCrypto/hashes) | 0.11.3 | MIT OR Apache-2.0 |
| [tar](https://github.com/composefs/tar-rs) | 0.4.47 | MIT OR Apache-2.0 |
| [tauri](https://github.com/tauri-apps/tauri) | 2.13.1 | Apache-2.0 OR MIT |
| [tauri-plugin-dialog](https://github.com/tauri-apps/plugins-workspace) | 2.9.0 | Apache-2.0 OR MIT |
| [tauri-plugin-opener](https://github.com/tauri-apps/plugins-workspace) | 2.7.3 | Apache-2.0 OR MIT |
| [tauri-plugin-single-instance](https://github.com/tauri-apps/plugins-workspace) | 2.5.5 | Apache-2.0 OR MIT |
| [tempfile](https://github.com/Stebalien/tempfile) | 3.27.0 | MIT OR Apache-2.0 |
| [thiserror](https://github.com/dtolnay/thiserror) | 1.0.69 | MIT OR Apache-2.0 |
| [thiserror](https://github.com/dtolnay/thiserror) | 2.0.27 | MIT OR Apache-2.0 |
| [tokio](https://github.com/tokio-rs/tokio) | 1.55.1 | MIT |
| [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [walkdir](https://github.com/BurntSushi/walkdir) | 2.5.1 | Unlicense OR MIT |
| [wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) | 0.2.131 | MIT OR Apache-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.45.0 | MIT OR Apache-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.61.2 | MIT OR Apache-2.0 |
| [xattr](https://github.com/Stebalien/xattr) | 1.7.0 | MIT OR Apache-2.0 |
| [zip](https://github.com/zip-rs/zip2) | 9.10.1 | MIT |
| [zstd](https://github.com/gyscos/zstd-rs) | 0.14.6 | BSD-3-Clause |

## Répartition

| Licence déclarée | Nombre |
|---|---|
| MIT OR Apache-2.0 | 243 |
| MIT | 129 |
| Apache-2.0 OR MIT | 58 |
| Zlib OR Apache-2.0 OR MIT | 19 |
| Unicode-3.0 | 18 |
| Apache-2.0 | 9 |
| Unlicense OR MIT | 7 |
| MPL-2.0 | 5 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| BSD-3-Clause | 4 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 3 |
| Zlib | 2 |
| ISC | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| OFL-1.1 | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | 1 |
| BSD-3-Clause AND MIT | 1 |
| BSD-3-Clause OR MIT | 1 |
| Apache-2.0 AND MIT | 1 |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | 1 |
| bzip2-1.0.6 | 1 |
| MIT AND BSD-3-Clause | 1 |
| CC0-1.0 OR MIT-0 | 1 |
| MIT OR Apache-2.0 OR Zlib | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| BSD-3-Clause AND BSD-2-Clause | 1 |
| 0BSD | 1 |

Projets écartés et raisons : [docs/LICENSING.md](docs/LICENSING.md).
