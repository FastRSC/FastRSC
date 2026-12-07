# fastrsc-cli's fuzz targets

libFuzzer targets, by [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), for the code that reads bytes from
outside: a game client's, a world's bot link, the HTTP API's requests, the website's and the release's JSON. The
bodies are in `src/targets.rs`; `fuzz_targets/` holds a three-line target for each.

| Target | What it reads |
| --- | --- |
| `frame_reader` | a client's bytes on a realm's port: cut as a connection's (its family taken up after its login), as each family's from the start, as a custom client's; each frame read encoded for its channel and read back the same |
| `channel_frames` | a world's bytes for a client of each family (`Outbound`): cut, ISAAC-ciphered, its configs frame given the launcher's key, a game message injected, a partial frame dropped |
| `login` | each family's login packet (rev 38 to 235, custom) and the custom pre-login frames, the RSA block as the plain block it decrypts to or decrypted with the launcher's key, and the session's order of them |
| `client_command` | a client's frame after its login read for a command, `::world` answered; a game message cut whole by its family's reader |
| `botlink` | a world JVM's bytes on a bot link: raw or as frames, after a WELCOME that grants zstd or not, the rest compressed as the server sends it or raw into the decoder; each channel's bytes to a family's `Outbound` |
| `http_api` | an HTTP request on a realm's port (the control port reads its requests the same way), answered against a stand-in directory |
| `json` | JSON as the website sends it: read, written and read again, read as each of the website's answers; a URL |
| `release` | a release's manifest, its signature, the record of the newest release taken, version comparisons |

## Running them

cargo-fuzz needs a nightly Rust; the crate's own builds keep the pinned one.

```sh
rustup toolchain install nightly --profile minimal
cargo +nightly install cargo-fuzz --locked
cd launcher-rs/fuzz
cargo +nightly fuzz build
cargo +nightly fuzz run frame_reader corpus/frame_reader seeds/frame_reader -- \
    -fork=2 -max_total_time=1200 -rss_limit_mb=1024 -max_len=70000 -timeout=10
```

`corpus/` and `artifacts/` are left out of git. A crash is written to `artifacts/<target>/`; run it again with
`cargo +nightly fuzz run <target> <file>`. Fix it so the input ends that one session or connection with an error, and
add the input as a unit test beside the code it crashed.

`seeds/` holds a few hundred inputs made from the parity vectors in `tests/vectors/`. `tests/fuzz_seeds.rs` runs every
target over its seeds in `cargo test`, on the pinned Rust.

## Each night

`.github/workflows/fuzz.yml` fuzzes half of the targets each night, each for 5.5 hours on its own runner, 4 at a time:
the targets at the even places of `Cargo.toml` one night, the odd ones the next. Each target's corpus carries over
from its last run as the artifact `corpus-<target>`, minimised with `cargo fuzz cmin` before each run. The nightly Rust
is pinned there (`NIGHTLY`); the flags are the ones above, with `-fork` on all the runner's cores and `-timeout=10`.

A crash, a timeout, an out-of-memory or a leak stops the target and fails its job at the step `Crash found`. Its input
and libFuzzer's output are not in the public log or in a plain artifact: they are encrypted to the maintainers' key, in
the artifact `fuzz-<target>`. A dispatch of the workflow takes the targets and the minutes each.
