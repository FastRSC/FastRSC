# The Rust server's fuzz targets

libFuzzer targets, by [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), for the code of `rust/` that reads bytes
from outside a world: a client's packets and logins, a WebSocket, a trusted proxy's header, a bot link, an engine link,
the map's links, the backbone's wire, the admin API, the importer's inputs, a data root's files. A panic on any of them
is a denial of service: on the game thread it stops the world.

Two umbrella targets bundle them, so the nightly run takes two jobs: `server_public` reads what any client can send,
`server_internal` what a trusted peer, an operator or a data root does. An input's first byte picks the target within
its umbrella (`src/targets/mod.rs`, modulo their count); with `FASTRSC_FUZZ_ONLY=<name>` every input goes to that one
target, the first byte included.

| Umbrella | Target | What it reads | Java's outcome held to |
| --- | --- | --- | --- |
| `server_public` | `client_decoders` | a packet of each family's decoder (custom, 38 to 235) and the hosted decoder, the context's flags as given, the RSA block decrypted with the vectors' key or plain | `server/tests/vectors/protocol/inbound-*.tsv.gz` |
| | `login_requests` | a login, a registration, an authentic registration, a recovery | `server/tests/vectors/login_requests.txt` |
| | `websocket` | an upgrade request, then frames on the link it makes (both deflate extensions, the bot subprotocol) | |
| | `proxy_header` | a PROXY protocol v1 or v2 header, cut | |
| | `bot_link` | a bot link's bytes after its preamble and HELLO, zstd or not | |
| | `map_frames` | a map control's frames, each read as a custom client's command | |
| | `map_token` | a map session's token | `map/tests/vectors/token-vectors.txt` |
| `server_internal` | `engine_link` | a hosted engine's frames, after its HELLO or raw, ticks between | |
| | `hosted_memory` | a hosted user's memory answers and records | |
| | `world_wire` | WorldWire frames fed into a map hub with viewers | |
| | `map_json` | the map's JSON, read and written again, applied to a hub | `map/tests/vectors/json-vectors.txt` |
| | `social_wire` | each backbone wire record (clans, invites, notes, presence, notices, auctions) | `backbone/tests/wire/vectors.tsv` |
| | `importer` | a website export, a preset | |
| | `admin_json` | the admin API's JSON | |
| | `admin_http` | a request on the admin API's HTTP server | |
| | `data_files` | properties, XML, org.json, gzip, bzip2, inflate, a zip, a jag archive, a conf | |
| | `java_regex` | a pattern and a text, through each `java::regex` call | |

Where a Java-written vector holds an input's outcome, the target holds the Rust one to it: the same record, the same
null, the same exception class.

`rust/daemon/fuzz` holds a third target, `world_packets`, which needs the data root named by `FASTRSC_DATA_ROOT`
(`gh-fuzz fetch` names the tests' default), a private input the nightly takes from enc/inputs (docs/fuzzing.md). It
plays on a world of a conf with the plugins installed: two players of any client families, and frames of any bytes
through the players' ticks as the game thread runs them, with items, stats, NPCs and view updates between. A panic
or a fault the server's guard does not take is a crash.

A fourth beside it, `world_lives`, plays players' lives through the whole server (`src/lives.rs`, docs/fuzzing.md §7): up to 16
join as a login admits them and do what the custom client can (walk, light fires, fight, cast, trade, duel, bank,
shop), then leave mid-action, one by one or many in a tick, by a logout, a lost connection, a kick or a death, or the
realm stops under them; and they join again. An input is a scenario: a conf, a seed of 8 bytes, a hub, and its steps,
the choices they leave open drawn from a `SplittableRandom` of the seed. A panic, a world failing fast, or a fault out
of the server's tick is a crash. Its seeds come from `cargo run --example lives_seeds -- seeds/world_lives 48`;
`cargo run --example lives_run -- <input>...` plays inputs outside the fuzzer, `FASTRSC_SCENARIO=1` printing each step.

## Running them

cargo-fuzz needs a nightly Rust; the crates' own builds keep the pinned one.

```sh
cd rust/server/fuzz
cargo +nightly fuzz build
FASTRSC_FUZZ_ONLY=client_decoders cargo +nightly fuzz run server_public corpus/server_public seeds/server_public -- \
    -jobs=2 -workers=2 -max_total_time=600 -rss_limit_mb=1024 -max_len=70000 -timeout=10
```

and for the world's packets:

```sh
cd rust/daemon/fuzz
cargo +nightly fuzz build -s none
FASTRSC_DATA_ROOT=<data root> cargo +nightly fuzz run -s none world_packets corpus/world_packets seeds/world_packets -- \
    -jobs=2 -workers=2 -max_total_time=1200 -rss_limit_mb=2048 -max_len=70000 -timeout=10
```

A process boots each conf and installs its world once, before the first input (about 15 s; a minute under the
address sanitizer), and runs each input in a fork of itself, on a copy of that world as installed: every input starts
from the same world, and none leaves anything behind. The forks' coverage comes back through shared memory. A fork
that crashes or hangs is run again in the process, where libFuzzer reports it as it reports any other. Long-lived
workers (`-jobs`) boot once each; `-fork`'s short jobs would boot again and again. It builds without the address
sanitizer (`-s none`), as the nightly does: a fork of the sanitizer's 5-times-larger process runs 4 times slower. A
plugin's recursion that would spend the stack fails the plugin, as on the game thread; one in the server's own code
that spends it is a crash, which libFuzzer's handler reports from a signal stack of its own.

`corpus/` and `artifacts/` are left out of git. A crash is written to `artifacts/<target>/`; run it again with
`cargo +nightly fuzz run <target> <file>`. Fix it so that the input fails only its connection, its request or its
packet, and add the input as a test beside the code it crashed.

`seeds/` and `rust/daemon/fuzz/seeds/` are made by `python3 -I seeds.py` from the Java-written vectors under `rust/`: synthetic,
no recording's bytes among them. `rust/daemon/tests/fuzz_seeds.rs` runs every target of the two umbrellas over its
seeds in `cargo test`, on the pinned Rust.
