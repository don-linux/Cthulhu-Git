---
name: check-other-targets
description: Use before pushing a change to Cthulhu Git that touches code behind cfg(windows), cfg(unix) or cfg(target_os = "macos"), or that renames something such code uses. Lints and checks the Windows and macOS targets from a Linux machine, so CI's native jobs are not the first to see them.
---

# Check the other targets

CI runs clippy and `cargo test` natively on Linux, macOS and Windows. Code
behind `cfg` for another platform is not compiled by a local `cargo clippy`,
so lint it for those targets before pushing.

## 1. Add the targets (once)

```bash
rustup target add x86_64-pc-windows-gnu x86_64-apple-darwin
```

## 2. Run the checks

```bash
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo check --locked --target x86_64-apple-darwin --all-targets
```

## 3. The C compilers they need

`aws-lc-sys` (TLS for the HTTPS requests, through `ureq` and `rustls`) and
`libmimalloc-sys` (the allocator) build C code in their build scripts, so each
target needs a C compiler of its own; the host's gcc cannot stand in.

- Windows: `x86_64-w64-mingw32-gcc` on `PATH` (MinGW-w64; on Debian, the
  `gcc-mingw-w64-x86-64` package).
- macOS: Apple clang with an SDK (osxcross).

Without one of them, say so in the report: the native CI job for that
platform is then the only check, and a failure there needs a fix pushed after
it.
