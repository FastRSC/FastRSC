# The bot language's fuzz target

A libFuzzer target, by [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), for the compiler (`../compile`): a script's
files nobody vouches for, as the lab's editor hands them over. The body is in `src/targets.rs`; `fuzz_targets/` holds the
three-line target.

| Target | What it reads |
| --- | --- |
| `bot_compile` | a program's files, compiled as a module and as a script: no panic, every error in one of the files, its span inside that file and on its characters' UTF-16 boundaries, and what compiles loaded by the runtime without a panic |

An input is one file, `main.ts`, or several: each after a line `//@file <path>`, the entry first.

## Running it

cargo-fuzz needs a nightly Rust; the crate's own builds keep the pinned one.

```sh
rustup toolchain install nightly --profile minimal
cargo +nightly install cargo-fuzz --locked
cd bot-lang-rs/fuzz
cargo +nightly fuzz build
cargo +nightly fuzz run bot_compile corpus/bot_compile seeds/bot_compile -- \
    -fork=2 -max_total_time=1200 -rss_limit_mb=1024 -max_len=70000 -timeout=10
```

`corpus/` and `artifacts/` are left out of git. A crash is written to `artifacts/bot_compile/`; run it again with
`cargo +nightly fuzz run bot_compile <file>`. Fix it so the input is refused with errors in the source, and add the input
as a test beside the code it crashed.

`seeds/bot_compile` holds the compiler snapshot's programs (`../compile/tests/snapshot.json`), which
`../harness/compile-snapshot.ts` writes with it. `../compile/tests/fuzz_seeds.rs` runs the target over its seeds in
`cargo test`, on the pinned Rust.

## Each night

`.github/workflows/fuzz.yml` fuzzes it each night with fastrsc-cli's targets (`launcher-rs/fuzz`), as
`docs/fuzzing.md` says.
