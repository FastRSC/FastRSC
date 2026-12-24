# Vendored crates

## tokio-postgres 0.7.19

`tokio-postgres/` is crates.io's tokio-postgres 0.7.19, the version `Cargo.lock` resolves, unchanged (its licences,
`LICENSE-MIT` and `LICENSE-APACHE`, kept) but for two methods added to `Client` in `src/client.rs`:

- `Client::bind_raw`: a statement bound to its parameters as a portal, as `Transaction::bind_raw` binds one;
- `Client::query_portal`: a portal's next rows, at most a number of them, as `Transaction::query_portal` reads them.

The crate gives both only on a `Transaction`, which it opens with its own `START TRANSACTION`; the game server's
connection (`rust/backbone/src/sql.rs`) opens its transactions as pgjdbc does (`BEGIN`, `BEGIN READ ONLY`) and reads a
statement's rows a fetch at a time inside them as `setFetchSize` does, so it needs them on the client. The root
`Cargo.toml` patches crates.io's tokio-postgres with this copy and keeps it out of the workspace's members, so the
workspace's `cargo fmt` and `cargo clippy` leave it alone. Moving to a newer tokio-postgres means copying that
version's source here and adding the two methods again.
