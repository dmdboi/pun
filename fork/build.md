# Building the fork locally

Upstream needs Rust 1.100, a C compiler, and (for the CLI binary) static PCRE2. CI uses Ubuntu runners with `gcc`/`mold`; this file records the non-root setup used on the development machine (a Linux x86_64 box without a system `gcc`/`cc`).

## Zig-based build without system gcc

On the dev box, Zig 0.15.2 is installed at `/home/max/Projects/.tools/zig`, with wrappers in `/home/max/Projects/.tools/bin` (outside this repo):

- `cc` / `c++` → `zig cc` / `zig c++`, translating the Rust-style target triple `--target=x86_64-unknown-linux-gnu` that `cc-rs` passes to Zig's `--target=x86_64-linux-gnu`. Zig 0.15 rejects `unknown-linux-gnu` in a target query.
- `zig-linker` → `zig cc`, used as the Rust linker (Rust's bundled `rust-lld` fails without glibc development libraries such as `libgcc_s.so`).

Build command (from the repo root):

```sh
export PATH=/home/max/Projects/.tools/bin:$PATH
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=/home/max/Projects/.tools/bin/zig-linker
export CC=cc CXX=c++ AR=ar
export PCRE2_SYS_STATIC=1
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0

# Faster benchmark-capable binary (no LTO, line tables only):
cargo build --locked --profile profiling -p punphp
# → target/profiling/pun

# Or the debug binary used by tests and CI:
cargo build --locked -p punphp
# → target/debug/pun
```

Notes:

- `CC=cc` resolves through `PATH` to the Zig wrapper; without the wrapper, `pcre2-sys` fails with `error: unable to parse target query 'x86_64-unknown-linux-gnu': UnknownOperatingSystem`.
- Zig prints `warning: zig cannot build new glibc version 2.43.0; providing instead 2.42.0`; the resulting binary runs on this host.
- Do not commit `.cargo/config.toml` or wrapper scripts with these absolute paths. CI has a normal C toolchain and does not need them. The wrappers can be recreated from these notes (or replaced with distro `gcc`/`clang` once available).

## Quick checks

```sh
cargo fmt --all --check
python3 scripts/check-rule-mapping.py
python3 scripts/test-rule-docs.py
python3 scripts/gen-rule-docs.py --check
```

The full upstream-style test suite (`cargo nextest run ...`) needs the oracle tools and corpus checkouts; Fork Nightly runs it on CI. Local benchmark runs use the external harness in `/home/max/Projects/bench/runner.py`; it currently runs `/home/max/Projects/.tools/bin/pun`, so point that symlink at `target/profiling/pun` (keeping a symlink to the release binary to switch back) or add a `--pun-bin` option to the harness.
