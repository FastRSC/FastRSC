# FastRSC

Written by the FastRSC launcher; edits are replaced.

Clients connect to the launcher on `127.0.0.1`, one port per realm. The launcher must be running (the window, or
`fastrsc-cli tunnel`).

## Values

`launcher.json`, beside this file: each realm's `port`, the `token_file`, and the login key (`rsa_exponent`,
`rsa_modulus`).

## Logging in

Connect to the realm's port and log in as usual, with:

- username: the character's name;
- password: the token in `token_file` (never print or share it);
- the launcher's RSA key from `launcher.json`.

## Worlds

`<Realm>/characters/<name>.properties` holds `world=<number>` or `world=default`. It is read at each login.

## API

On each realm's port, with `Authorization: Bearer <token>`.

### GET /worlds

The realm's worlds; `?character=<name>` adds that character's world.

### GET /characters

The signed-in user's characters in the realm.

### POST /characters/<name>/world

Body `{"world": 3}` or `{"world": "default"}`.

### POST /play

Sent first on a game connection (`Upgrade: fastrsc-game`, body `{"world": 3}`): picks the world for that login.

## Commands

`fastrsc-cli tunnel`, `token`, `characters`, `world <character> <realm> <n|default>`, `ports`, `connection <realm>`.
