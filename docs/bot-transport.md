# fastrsc: the bot transport

Built in part: §12 says what runs, the wire as built, and where it departs from this design. The bot transport is a fastrsc-only wire that carries many characters over one connection,
so one user can run a swarm of, say, 100 bots with no proxies. Upstream claims cite `File.java:line` at `273e630b6`;
paths are under `server/src/com/openrsc/server/` unless they start with `plugins/`.

## 1. Decisions (the user's, 2026-11-30)

The launcher's tunnel (`docs/launcher-tunnel.md`, the user's, 2026-12-04) overrides those its §9 lists: one link per
JVM, signed in once as the user, carrying every family.

- **fastrsc welcomes big swarms and upstream does not,** and the user does not want to hassle upstream. So the wire is
  deliberately incompatible with upstream's. A client built for it runs 100 bots on one TCP connection; porting it back
  to upstream means untangling it into one TCP connection per bot and adding SOCKS proxies.
- **Normal clients keep every upstream protocol** as today (`docs/protocol-layer.md`).
- **No password on the bot wire (the user, 2026-12-02).** A channel opens with an account's name and a login token,
  nothing else. Tokens are not minted in-protocol: a person gets one by signing in on the website, a headless runner by
  the launcher's device-code flow (`docs/launcher.md`, branch `launcher`); tests and load tests have the operator mint
  them straight into the token store (§12.4). A password change, a ban or "log out everywhere" revokes them, as every
  login token (`session_tokens`' trigger).
- **WebSocket through Cloudflare is the public wire (the user, 2026-12-02).** fastrsc launches WebSocket-only through
  the tunnel; the bot port's TCP stays for loopback and tests.
- **The RSC game packets stay.** A character's channel carries the custom family's packet bodies, or the 235 family's
  where the realm takes it. Existing bots port by swapping their transport layer; scripts are untouched. No
  structured-state API: the user rejected it on bandwidth, and because people run existing bots.
- **The transport:**
  - TCP, and WebSocket for browser tools;
  - fastrsc's own framing, with varint channel ids;
  - output batched per tick, one write per connection;
  - no RSA and no ISAAC;
  - zstd streaming per connection, server to client, negotiated at the handshake.
  - gRPC, HTTP/2, HTTP/3, protobuf and Cap'n Proto were set aside. Shuffling opcodes or fields is cheap but of little
    value.
- **Compression is required on every remote link (the user, 2026-12-02).** It is the point of the protocol: a
  7,800-bot load test through the tunnel sent about 101 Mbit/s uncompressed. Only a link from loopback may go without
  (§7.3).
- **Bots are ordinary players:**
  - the same inbound path as a client's packets (per-tick rules, reach, packet limits, the replay's inbound log);
  - no extra information;
  - no bot marker anyone else can see;
  - on both realms, Radium and Kimchi;
  - a registered `D-` deviation, configurable per realm (§10).

## 2. Overview

```
launcher ──one link (TCP or WebSocket, TLS, zstd but from loopback)──> a JVM's bot port
  channel 0: Alice, world 1, 235  ┐                                   ┌ BotChannel 0 ─┐ world 1
  channel 1: Bob, world 2, custom ├─ varint-framed DATA and control ──┤ BotChannel 1 ─┼─> NetEvents, as any Connection's
  channel 2: Carol, world 2, 69   ┘                                   └ BotChannel 2 ─┘ world 2
```

As built (§12): a link is one JVM's and its user's, a channel any family's; the bullets below on one world a link and
two families are the earlier design, superseded by `docs/launcher-tunnel.md` §6.

- A **link** is one connection from a client to one world's bot port.
- A **channel** is one character on a link. The engine sees each channel as a `Connection` of its own
  (`net/Connection.java`): its own accept ordinal, `FrameDecoder`, packet filter entry, `Session`, player and
  recording. It never sees the link.
- Inside a channel run the family's own frames after login: the custom client's u16 frames, or the 235 frames without
  ISAAC. That is why a bot's packet encoders and decoders are untouched.
- A link serves **one world** (the user, 2026-11-30). A swarm on three worlds opens three links.
  - Batching per tick needs one tick clock, and each world ticks on its own thread (design §5).
  - A link per realm would lock in one JVM per realm, since one connection would have to reach every world of it. That
    would block spreading a realm's worlds over JVMs and machines (design §8, Packing).

## 3. The wire format

Notation: `uv` an unsigned LEB128 varint (as `docs/2026-11-13-record-replay.md` §10.3), `sv` a zigzag varint, `str` a
`uv` byte length then UTF-8, `bytes` a `uv` length then raw bytes, `u8`, and `i64` 8 bytes big-endian.

### 3.1 Ports and wires

- **TCP:** `bot_transport_port`, one per world, set beside `server_port` in the realm's `.properties`. It is never the
  game port, so the first-frame classification of the 13 families (protocol-layer §6, Appendix D §1.3) is left alone.
- **TLS:** required on the bot port; plaintext only on loopback, for tests (§3.12).
- **WebSocket:** the world's WebSocket port and path (`ws_server_path`, D-ws-server-path on branch `web-client`), with
  the subprotocol `fastrsc-bot.1`. A client offering `binary` gets today's game wire. Binary messages carry the same
  byte stream as TCP, and message boundaries mean nothing, as for the game wire (protocol-layer §7.2). The server sends
  one message per flush.
- **Preamble:** the client's first 5 bytes are `F R B T` and the protocol version (`02` as built, §12.2). Anything else gets
  `ERROR(bad_preamble)` and a close.

### 3.2 Framing

Every frame is a `uv head`, a `uv length`, then `length` bytes of payload.

- **An even head is DATA** for channel `head >> 1`: the payload is the next bytes of that channel's stream. Channels 0
  to 63 cost one byte of head.
- **An odd head is a control frame** of type `head >> 1`:

| Type | Name | Direction | Payload |
|---|---|---|---|
| 0 | HELLO | C→S | `str client` (e.g. `plutonium/1.4`, for logs); `uv capabilities` (bit 0 zstd server→client); `u8 zstd_max_window_log`, with bit 0 alone (10 or more) |
| 1 | WELCOME | S→C | `uv protocol`; `uv capabilities` (granted); `uv world`; `str realm`; `uv count` and `sv version` each (the versions this world takes here); `uv max_channels`; `uv max_frame`; `uv opens_in_flight`; `uv heartbeat_s`; `uv hold_s` (§3.10); `bytes configs` (the world's configs packet body, what the custom configs request on opcode 19 answers, protocol-layer §6) |
| 2 | OPEN | C→S | `uv channel`; `sv version`; `str username`; `u8 credential` (0 password, 1 token); `bytes secret` (the password's UTF-8, or the 32 token bytes); `u8 want_token`; `str label` (names the token: host, tool); `i64 uid`; `bytes limits` (the custom login's limitations as its packet carries them, `LoginPacketHandler.java:509-535`; empty for 235) |
| 3 | OPENED | S→C | `uv channel`; `u8 status` (§3.4); `u8 code` (the upstream login code, §3.4); `bytes token` (empty, or 32 bytes when one was minted or rotated); `uv token_expires` (Unix seconds, 0 for none); `uv retry_after_ms` (THROTTLED: when the bucket holds a token again; else 0) |
| 4 | CLOSE | C→S | `uv channel` |
| 5 | CLOSED | S→C | `uv channel`; `u8 reason` (0 closed by the server, 1 answer to CLOSE, 2 link rules: the channel's queue past 4 MiB, §3.8, its player held as a lost link's, 3 taken over by a reattach, §3.10) |
| 6 | BATCH | both | `uv seq` (this side's batch number on the link, for logs and tests) |
| 7 | PING | both | `uv nonce` |
| 8 | PONG | both | `uv nonce` |
| 9 | ERROR | both | `uv code`; `str text`; the sender's last frame, after everything it queued before (each world's batch included), then the link closed |

- **Limits:** a frame's length is at most `max_frame` (1 MiB). A longer DATA run is split into several frames.
- **Channel ids are the client's**, unique among the link's open channels. An id is free again once the client has
  received CLOSED for it, or an OPENED whose status is not OK.
- **DATA before OPENED OK,** or for a channel not open, is a protocol error: `ERROR(protocol)` and a close.
- **Overhead:** about 3 bytes per channel per flush, plus one BATCH frame.

### 3.3 The handshake

As built, HELLO, WELCOME, OPEN and OPENED are §12.2's.

1. The client sends the preamble and HELLO, within 10 s of connecting.
2. **Compression is required** (§7.3): under `bot_transport_compression: required`, the default, a HELLO that does not
   offer zstd is answered `ERROR(10, compression required)`, uncompressed, and the link is closed, unless the client's
   address is a loopback one (127.0.0.0/8, ::1).
   - The address is the one the transport resolved for every per-host rule (§6.3): over WebSocket through the tunnel,
     `CF-Connecting-IP` from a trusted proxy (D-trusted-proxies), so a remote client behind cloudflared on loopback is
     held to the rule. A deployment that does not trust its tunnel's address sees every link as loopback's, for this
     rule as for every per-host cap.
   - A HELLO of the client's name alone, with no capabilities, offers nothing.
   - A window below 10 (zstd's least) is `ERROR(3)`.
3. The server answers WELCOME, uncompressed. Every HELLO that offered zstd is granted it, from loopback too: WELCOME's
   capabilities carry bit 0, and every server byte after WELCOME is one zstd stream (§7). The window is the client's
   offer capped at 2^20.
4. The client may then open channels. Its own bytes are never compressed: what a swarm sends is a few bytes per bot per
   tick, and decompressing input would cost the server a context and a bomb guard per link.

WELCOME's `configs` serves a client that reads world settings
before its login, as the runner's `PreLoginConfigsClient` does today.

### 3.4 Opening a channel

As built (§12.2, §12.3): the link's session alone, no credential in OPEN, no password open and no minting; the
paragraphs below on credentials, `want_token` and TOKEN_REJECTED are the earlier design, superseded.

OPEN is a login. It becomes a `LoginRequest` with the version, username, uid and limits a custom or 235 login packet
carries (`login/LoginRequest.java`), plus a credential, and it goes through `Logins`' checks in their order (§5). There
is no session id, no RSA block, no XTEA block and no ISAAC seed.

- **Password open:** the game password, as the custom login's plain mode sends it. It goes through the ordinary lane:
  per-IP login rate, password guesses, bcrypt on the two `Hashing` threads, `VerifiedPasswords`. With `want_token`, a
  success also mints a token (§4).
- **Token open:** the token is checked in the store read that loads the account (§4.2), with no bcrypt. It goes through
  the bot lane (§5).

OPENED answers each open once. `code` is what the family's login would have answered: the custom table for a custom
version (success is `LOGIN_SUCCESSFUL` by group, 64 for a player, `LoginResponse.java:53`), the 235 table untranslated
for 233 to 235.

| Status | When | `code` | What the library does |
|---|---|---|---|
| 0 OK | joined at the next tick, as any login, or reattached to its held player (§3.10) | the success code | hands the bot its channel |
| 1 REFUSED | a login check refused it: 3 bad password, 4 already logged in, 5 client version, 7 attempts, 11 or 12 banned, 14 world full, 24 not accepting | upstream's code | reports the code, as the bot's own login handler expects it |
| 2 TOKEN_REJECTED | token unknown, expired, revoked or of another account | 3 | opens again with the password if it holds one, else reports 3 |
| 3 BOT_LIMIT | the link's channels, the host's bot players or the user's cap (§5.3) | 6 (`IP_IN_USE`, the nearest meaning) | reports 6 |
| 4 THROTTLED | past the link's opens in flight, or a token open finding its host's or user's bucket empty (§5.1) | 7 (`LOGIN_ATTEMPTS_EXCEEDED`) | waits `retry_after_ms` and opens again; the library paces opens so this is rare |
| 5 NOT_TAKEN | a version this world does not take over the bot transport | 5 (`CLIENT_UPDATED`) | reports 5 |

- A status other than OK ends the channel; no CLOSED follows.
- Upstream closes a refused custom connection unless the code has bit 0x40 (protocol-layer §6). A channel always ends
  at a refusal. No refused open loads anything (U3).

### 3.5 Inside a channel

As built, every family has a channel (§12.2's table).

After OPENED OK, the channel's DATA is the family's stream as it runs after login.

- **Custom** (10009, 10010): server to client, a u16 length counting itself and the opcode; client to server, a u16
  counting the opcode and payload (`protocol/Outbox.java`, protocol-layer §6). The first packets are a custom join's,
  `SEND_SERVER_CONFIGS` first.
- **235** (233 to 235, APOS's 234): the authentic frame layout with the opcode in the clear, `Codecs.Framing.CLEAR` as
  115 to 177 use it, and no ISAAC either way. The decoder, generators and profile are the 235 family's.

A bot's heartbeat (opcode 67 after 5 s idle, as IdleRSC, Plutonium and the runner send it), its logout request and
everything else are game packets in its channel, as on a socket.

### 3.6 Closing

**The server's close crosses the client's frames.** The server ends channels on its own (a logout's confirm, a kick, a
refused packet, a takeover), and the client learns it only when CLOSED arrives; until then it may still send DATA, or
its own CLOSE, for the id. So once the server has sent CLOSED for an id, DATA and CLOSE for it are dropped silently until
the client OPENs that id again: the client frees an id only on CLOSED or on an OPENED that is not OK, so an OPEN is the
only point of reuse. DATA or CLOSE for an id never opened on the link still ends the link with ERROR 3.

| Event | Engine sees | As upstream |
|---|---|---|
| Client CLOSE | `NetEvent.Closed` for the channel: the player asked to leave at once, or once it can, never held | a socket closed by its client: asked to leave at once, or once it can (`RSCConnectionHandler.java:137-151`; `UnregisterRequest.java:44-71`) |
| A logout packet in the channel | a logout; after the confirm, the engine's `closeAfterWrites` sends CLOSED once the confirm is out | `ActionSender.java:1146` |
| The engine's `close()` (a kick, a refused packet, a framing stall, U5) | CLOSED after what was written before | Netty's close (`net/Connection.java`) |
| The link lost | `Closed` for every open channel, in channel id order, each player held as for CLOSE | every socket lost at once |
| A reattach of the channel's player on another channel | CLOSED reason 3; nothing else for the player | none: upstream refuses the second login (U1) |

### 3.7 Batching

- **Server to client:** a channel's `write` appends a DATA frame to the link's pending batch. The link ends the batch
  with a BATCH frame and hands it to its writer at a **flush point**: after the tick's update phase has flushed every
  player (`GameServer.flush`), and after any login pass that wrote. That is one write per link per tick, plus one per
  pass that answered an open. Today each player's buffer is one write (protocol-layer §4, design §5); upstream does a
  `writeAndFlush` per packet.
- **BATCH carries no tick number,** only the link's own sequence, so the bot learns nothing a socket would not tell it:
  a custom client already gets its tick's frames in one burst.
- **Client to server:** a client should send its bots' packets as one write per tick, ended by its own BATCH, right
  after the server's BATCH arrives. The server processes whatever has arrived by each player's turn in the tick, as for
  a socket.

### 3.8 Backpressure and limits

| Limit | Default | Over it |
|---|---|---|
| Links per IP | `bot_transport_max_links_per_ip` (4), within `max_connections_per_ip` (20) | closed at accept, before TLS (§3.13) |
| Links per IP not yet past WELCOME | 2 | closed at accept, before TLS |
| TLS handshakes | a bucket of 4 per host, refilled at 1 a second; 50 a second for the JVM | closed at accept, before TLS |
| HELLO | within 10 s | link closed |
| Channels on a link | 256 | OPENED BOT_LIMIT |
| Opens in flight on a link | 32 | OPENED THROTTLED |
| Token opens, per host and per user | buckets of 600, refilled at 10 a second (§5.1) | OPENED THROTTLED |
| Bot players per IP, realm-wide | 1,000 | OPENED BOT_LIMIT (§5.3) |
| Frame length | 1 MiB | ERROR, link closed |
| Bytes queued to write, one channel | 4 MiB, a socket's (U7) | the channel alone is dropped, as U7 drops a socket: its bytes waiting go, CLOSED (2, link rules) is sent, and its player is held as a lost link's (§3.10); the link's other channels play on |
| Bytes queued to write, the link | `bot_transport_queue_kib_per_player` (64 KiB) times the channels open on it, never less than 4 MiB | the link is dropped: every channel closes as lost, and reattaches as after any lost link |
| Silence | 45 s with no frame in either direction | link closed |

A link's bytes waiting are counted from its last batch handed to the socket. A world's worst case is bounded by its
characters: `max_players` times `bot_transport_queue_kib_per_player`, 125 MiB at 2,000 and 64 KiB, besides the 4 MiB
floor of a link with fewer than 64 channels. A link of 64 channels or fewer reaches its 4 MiB floor no later than one
channel reaches its own 4 MiB, so the channel's bound drops a channel alone on a link of more.
The metrics take the open links together, never a series a link, as links come and go by the hundred, each with an id
of its own: their count, channels (summed, and the most on one), opens in flight, the most any has had waiting since it
opened (`fastrsc_bot_link_queue_peak_bytes`), the longest write under way and the longest since a write ended, and the
bytes read and written (`docs/deploy.md`). The log says when a link is up, and when it ends one line with its first cause (closed by
the client, a read or write that failed, silence, the queue bound, an ERROR either side sent), its lifetime, channels,
bytes and last write. A writer that fails for any reason ends its link, as a failed write does.

The per-channel rules are upstream's, unchanged: `max_packets_per_second` (`RSCPacketFilter.java:344-377`, the packet
dropped and the channel closed, `RSCConnectionHandler.java:110-115`), `packet_limit` (`Player.java:2401-2411`), frames
up to 65,537 bytes and U5's stall, and the client activity timeout.

### 3.9 Heartbeats

- The server sends PING after `heartbeat_s` (15) without sending anything. With channels open, a BATCH goes out every
  tick, so PING matters only on an idle link. Either side closes after 45 s of silence.
- A link's PING, PONG and BATCH never count as a character's activity. Only a game packet in a channel sets
  `lastClientActivity` (`GameServer`, the packet path), so the 30 s client activity time-out
  (`GameStateUpdater.java:116-118`) and the idle logout treat a bot as they treat any client.

### 3.10 Reconnecting: reattach

There is no resume protocol (the user, 2026-11-30: *"shouldnt it 'just work'? ie it auths with a character thats still
resumable so it does?"*). A client that lost its link connects again and opens its channels as usual, with its token
or password. An open that authenticates for a character still in the world from a lost or stalled bot channel
**reattaches** to that player instead of being refused 4.

**What a blip does to a swarm.** Take 100 bots on one link, and a home router that drops the connection for 3 s.

1. The server sees the link closed. Each channel is a lost connection, but a bot channel's player is **held** in the
   world as a client's whose connection was cut where the world sees nothing: it stands where it was until the 30 s
   activity time-out (`GameStateUpdater.java:116-118`) or a logout takes it out, as upstream keeps a silent client's.
2. The client connects again and opens 100 channels with their tokens.
3. Each open finds its player held and reattaches (below). The bots carry on where they were; nothing logged out, no
   final save, no join.
4. To other players, the swarm stood still for 3 s.

What changes past the hold, or without it:

- **No reconnect within the hold:** each player leaves as upstream's lost connection does: at once if it can log out,
  else once it can, a fight's end or its time limits (`UnregisterRequest.java:44-71`, `Player.java:818-835`).
- **Until it has left,** an open still reattaches to it. So a fighter left in its fight can be picked up again.
- **A restarted bot process** reattaches just the same. The full login state it is sent (below) replaces whatever it
  knew, so a client with no state, or a stale one, is fine.

**Reattaching**, between ticks at the pass that answers the open, as a join is applied:

1. **The old channel:** if it is still open (a stalled session: the server has not seen it die), it is taken over. It
   gets CLOSED with reason 3 (taken over) and goes with nothing else done: no logout, no unregister.
2. **The session:** the player's session moves to the new channel: its `Session`, the packet filter's entry, a fresh
   `lastClientActivity`. Any pending lost-connection unregister is cancelled.
3. **The full login state** is sent as a fresh login sends it, in the family's join order (protocol-layer Appendix D
   §4): configs, world info, stats, experience, inventory, equipment, settings, friends and ignores, quests, fatigue
   and the rest. The player's own position and region come first. A first login's grants are not made again: a
   character reattached in its first session gets no second set of starter items, and its appearance screen only while
   it is still open.
4. **The views** are emptied: known players, NPCs, scenery, boundaries, ground items and appearances. The next tick
   sends everything in range as new, as to a player who has just joined.
5. **Interfaces** a fresh login cannot show are ended as the game ends them for a player who walks away:
   - a trade or duel window is declined;
   - the bank and a shop are closed;
   - an open menu is cancelled;
   - a sleeping player is sent the sleep screen again.

   Combat, prayers, poison, skull, the walk queue and every event run on untouched.
6. **OPENED** answers OK with the success code, so the bot sees an ordinary login.

**The old channel still alive: take over (recommended), or refuse.**

- **Take over** answers the common case: a TCP connection the server cannot yet see is dead (no RST after a router
  reset, a laptop asleep). Refusing would keep the bot out until the server's 45 s silence close, longer than the
  hold.
- **The cost:** two copies of a bot with the same token (a mistaken double start) would take the character from each
  other. Against that, CLOSED reason 3 tells the old client it was taken over. The libraries report it loudly and
  never reopen on their own, so the second copy wins once and the first stays out.

**Logout stays instant.** An explicit logout packet logs out as upstream's does: at once if the player can log out,
else "can't logout" (`LogoutRequest.java:12-20`, `Player.java:818-835`: in combat, within 10 s of it, a duel, a
recent exchange). It is never held. So are:

- a kick;
- a ban;
- the activity time-out (a silent channel's player leaves after 30 s, as upstream's);
- a channel the engine closed.

A client CLOSE without a logout is its client's leaving, as a socket its client closes: the player is asked to leave at
once, or once it can, and never held. Only a link lost is held. The libraries' `logout()` sends the game's logout packet.

**Bot transport only.**

- **Reattach needs both sides to be bot channels:** the held or stalled player's and the new open's.
- **A player on a game-port or WebSocket client** is refused 4 to a bot open while it is in the world.
- **A game-port login** of a bot channel's player is refused 4, as upstream's second login is (U1).
- **No hold for normal clients:** a normal client's lost connection is unregistered as upstream's.
- **The deviation:** the hold and the reattach are **D-bot-reattach** (§10.1).

**The fence** (the session lifecycle on branch `session-lifecycle`, `docs/item-integrity.md` §15.4) decides each open
by the account's state:

| Fence | Open |
|---|---|
| none (GONE) | an ordinary login: claim, load, join at the next tick |
| LOADED (answered, its join held for the next tick) | refused 4. The pending join is a login in flight; the library retries next tick. Its connection closed meanwhile never joins (D-closed-before-join) |
| IN_WORLD, bot channel held, stalled or open | **reattach**. No claim: this world holds the session already (design §8). No load: the player is the live one |
| IN_WORLD, a normal client's | refused 4 (U1) |
| DEPARTING (its logout's pass took its final row) | refused 4 until the final save commits, then an ordinary login. A departing player is frozen and never reattached |

**Another world.** A held player is on the world it was on. An open on another world of the realm finds the account's
session held there (the session claim, design §8) and is refused 4 as a hop is, until the player leaves.

**Security.**

- **A reattach authenticates exactly as a login:** the token, or the password with bcrypt and the per-host guesses.
  There is nothing to steal beyond what a login needs: no link id, no resume secret.
- **A takeover with a stolen token is no worse than a login with it.** Had the bot been offline, the thief would have
  logged in. With the bot online, the thief would otherwise have waited for its next drop. Either way the remedy is the
  same: "log out everywhere" or a password change, both of which revoke the token (§4.4).
- **Takeovers are recorded:** the login history keeps each one, with both links' addresses, and the owner's token list
  shows the token's last use and address.
- **Only by the account's own credentials:** a reattach cannot cross accounts. One token opens one account (§4.5).

**Bytes and replays.**

- The new channel is a new connection (its own ordinal, CONN_OPEN, BOT_OPEN with a reattach flag). Its stream starts
  with the login state, as a join's does. The old one ends with SERVER_CLOSE.
- Whether an open reattaches depends only on the fence at the pass that answers it, so a replay decides the same.
- The hold is counted in ticks of the game clock (design §5, two clocks), so a replay holds the same ticks.

### 3.11 Errors

ERROR codes end the link: 1 bad preamble, 2 unsupported protocol, 3 protocol (a malformed frame, DATA on a channel not
open, a duplicate open), 4 frame too long, 5 queue bound, 6 too many links or handshakes from the host (§3.13), 7 server stopping, 8 banned host (an IP
ban, `isHostIpBanned`), 9 TLS required, 10 compression required (a remote HELLO offering no zstd, §3.3). A channel's own errors are its family's, exactly as on a socket, and end the
channel with CLOSED, never the link.

### 3.12 TLS

TLS is required on the bot port (the user, 2026-11-30). With no RSA, the password and the token cross in OPEN, so
without TLS anyone on the path could read them.

- **Detection:** sniffed on the first five bytes, as `WebSocketWire` does (protocol-layer §7.3), with `net/Tls`'s
  certificate, which is reloaded on the hour.
- **Plaintext:** a link opened in the clear from anywhere but loopback is answered `ERROR(9, TLS required)` and closed.
  Loopback stays open in the clear, for the tests and the load test (§10.4).
- **Threads:** links are few, so the bot port can run on blocking sockets on virtual threads, as the WebSocket port
  does (`SocketTransport`), with `SSLSocket`, not `SSLEngine` on the shards. A link's writer waits on a `ReentrantLock`'s
  condition, never in `Object.wait`: a virtual thread there can stay mounted on its carrier ("Native or VM frame on
  stack"), and a few such writers held every carrier of a realm on JDK 27.0.1, stopping all of its virtual threads.

**The cost: negligible.**

- **The handshake is once per link,** not per character: one ECDHE key exchange and a certificate signature, about
  1 ms of server CPU. A swarm of 100 pays it once.
- **A reconnect** may reuse a TLS session ticket, which skips the key exchange.
- **Bulk:** AES-GCM, which the JDK runs on the CPU's AES and carry-less multiply instructions at gigabytes a second a
  core. The heaviest case of §7 is a full world of 2,000 bots, uncompressed: 5 MB a tick, about 8 MB/s. That is well
  under 1% of a core. Compressed (§7.1), it is a few kB/s a link.
- **Bytes:** a TLS record's 29 bytes of framing on a batch of kilobytes.

**The certificate.** The bot port is direct TCP to the box, not through the website's Cloudflare tunnel (which carries
HTTP and WebSocket). It needs a hostname resolving to the box's address and a certificate for that name. The options,
for later:

| Option | Needs | Note |
|---|---|---|
| Let's Encrypt, DNS-01 | a DNS record not proxied by Cloudflare (e.g. `bots.<domain>`) to the box's public address; a Cloudflare API token for the challenge; certbot or lego renewing every 60 days | no port 80 on the box; `net/Tls` picks up the renewal on the hour |
| Let's Encrypt, HTTP-01 | port 80 open on the box | the website is behind the tunnel, so this means opening another port |
| A private CA or self-signed certificate, pinned by fingerprint in the libraries | no DNS name, only the address | no renewal outside our control; every client must carry the pin; the sidecar and libraries ship it |
| WebSocket through the tunnel (`wss://`, subprotocol `fastrsc-bot.1`) | nothing new: Cloudflare's certificate | Cloudflare's TLS and limits on long-lived WebSockets; zstd required, so a browser tool needs a zstd decoder of its own (§7.3); the client's address from `CF-Connecting-IP` (D-trusted-proxies) |
| Cloudflare Spectrum (TCP proxy) | a paid plan | the TCP port behind Cloudflare's edge |

### 3.13 Misuse and denial of service

The user expects some clients to open one link per bot, and the bot port is a direct TCP port anyone can reach.

- **One link per bot:** at most `bot_transport_max_links_per_ip` (4) links from a host. The fifth is answered
  `ERROR(6)` with a text that says what to do: "too many links from your address: open your bots as channels of one
  link per world". Channels per link (256) and bot players per host (1,000) are the swarm's room.
- **Handshake floods:** a TLS handshake costs the server about 1 ms of CPU, so connects are rated before any TLS work:
  - a bucket per host (4, refilled at 1 a second);
  - one for the JVM (50 a second);
  - at most 2 links per host not yet past WELCOME, each given 10 s.

  A connect over any of them is closed at accept, with no handshake and no ban.
- **Channel churn:** the token buckets (§5.1) and the opens in flight (32) rate the opens. A password open pays the
  per-host login rate and guesses, as any login.
- **Bans:** an IP-banned host's connects are closed at accept, as upstream's are.
- **Later, with the hostname and certificate (§3.12):** protection against volumetric DDoS of the direct TCP port.
  Nothing in the server can absorb a flood that fills the line. Cloudflare fronts HTTP and WebSocket through the
  tunnel but not raw TCP, except with Spectrum (paid). The options:
  - Spectrum;
  - the bot transport over WebSocket through the tunnel for everyone;
  - a filtering front (a VPS or provider with DDoS protection) relaying to the box;
  - the port open only to known addresses.

## 4. Tokens

Superseded in part (the user, 2026-12-02): the bot wire takes the existing login tokens (`SessionTokens`,
`session_tokens`), which the website and the launcher mint (`docs/launcher.md`), never a password, and
mints none itself. §4.1 to §4.3's in-protocol minting, rotation and per-account bound are not built; §4.4's revocation
is the token store's trigger, for every token. §12.3 says how an open meets the store.

### 4.1 Generation

- 32 bytes from `SecureRandom` live. Under the test capability they come from a keyed stream (`bot-token`, owned by the
  account's hash), so a replay mints the same bytes (§6.5).
- Binary on the wire. The libraries store them as base64url.

### 4.2 Storage

A table in the deployment's schema (`docs/schema.md`), one row per token:

| Column | Holds |
|---|---|
| `token_hash bytea primary key` | SHA-256 of the token. The token has 256 bits of entropy, so a fast hash is enough; bcrypt would rebuild the queue tokens exist to skip |
| `account_id` | the account it opens, `on delete cascade` |
| `created`, `last_used`, `expires` | wall times (design §5, the two clocks) |
| `replaced_by bytea`, `replaced_at` | rotation (§4.3) |
| `label`, `last_ip` | for the owner's list on the website, and for "log out everywhere" |

- The login's account read (design §7: one statement) joins the row by hash and account. A token open costs no extra
  round trip, and `last_used` rides on the claim.
- The token itself is never stored, logged or recorded (§6.5).

### 4.3 Lifetime and rotation

- **Expiry:** after 30 days unused (`bot_transport_token_idle_days`), and at 180 days whatever its use
  (`bot_transport_token_max_days`).
- **Rotation:** a token open with a token older than 7 days is answered with a fresh token in OPENED. The old one stays
  valid until the new one is first used, or for 24 h, so an answer lost on the way never locks a bot out.
- **At most 8 live tokens an account** (one per machine or tool). A ninth evicts the least recently used.

### 4.4 Revocation

Every write of a game password deletes the tokens of the accounts it covers, in the same transaction. That makes it a
store invariant, not something each caller must remember. The writes are the in-game change (`Logins.changePassword`,
`passwordChanged`), the website's change, and staff and operator resets (`docs/account-changes.md`). With users, the
game password is the user's (`docs/2026-11-27-users-and-accounts.md`), so a change revokes every account the user owns.

The other triggers:

- **A ban** deletes the account's tokens, and with users every token of the user. An unbanned account opens with its
  password again.
- **"Log out everywhere"** (the website; later per token from the list) deletes the tokens and logs the user's online
  characters out: a logout request, then the connection closed, never a kick (D-self-service-logout).
- **Revocation and online sessions:** revocation does not end a session already open, apart from "log out everywhere".
  The next open finds the token gone and gets TOKEN_REJECTED.

### 4.5 One token per account (recommended)

**Recommended: one token per account,** not per user and not per character.

- **Not per user:** a per-user token would let one secret open all 100 of a user's accounts, so one leak loses them
  all. The library keeps 100 tokens as easily as one.
- **Not per character:** an account is what logs in and holds the one session (design §8). A per-character token would
  need another for each realm, for nothing.
- **Users are not built yet,** and accounts are. Revocation fans out to the user's accounts when users come (§4.4).

### 4.6 Threat model

| Threat | Exposure | Mitigation |
|---|---|---|
| A token stolen from the bot's machine | Plays that account until revoked: trades, drops, everything a logged-in player can do. It cannot change the password (the in-game change needs the old one), cannot sign in to the website (the game password does), and cannot mint tokens (only a password open mints) | Per-account scope; expiry; the owner's list (label, last IP, last use) and "log out everywhere"; a password change |
| The database leaked | Hashes only | Opening needs the token itself |
| The wire sniffed | Plain TCP would carry the password and token in the clear | TLS required on the bot port; plaintext only on loopback (§3.12) |
| Guessing | 2^256 | Tokens are not password guesses. A swarm's 100 tokens failing after a password change must not use up the host's guess budget (`max_password_guesses_per_five_minutes`, `LoginRequest.java:208-210`) and lock out the owner's own client. A failed token open spends a bucket token like any open; a refused one is given back (§5.1) |
| A rotated token replayed | Valid until the new one's first use or 24 h | Then dead |

## 5. Login queue and admission

### 5.1 Two lanes

Today a pass takes at most `max_logins_per_server_per_tick` (5) logins into its lane, one in flight at a time, as
upstream's one login thread (`Logins.runBetweenTicks`, `LoginExecutor.java:64-69`, U28). Each waits for bcrypt or for
the `VerifiedPasswords` pause, which keeps a cached match as slow as the bcrypt that made it.

- **The human lane** is unchanged. It takes every game-port login and every **password** open of the bot transport.
  Those pay bcrypt, the per-IP login rate (`LoginRequest.java:172-174`, 2 a second) and the guesses, as any login.
- **The bot lane** takes token opens alone:
  - **Rate:** a token open takes one token from two buckets (the user, 2026-11-30): its host's and, once users exist,
    its user's.
    - Each bucket holds `bot_transport_open_burst` (600) and refills at `bot_transport_open_refill` (10 a second).
    - An open finding either bucket empty is answered THROTTLED with `retry_after_ms`, and holds no server state.
    - A refused open gives its token back, so a swarm's failures after a password change cost nothing.
    - The buckets are per realm and in memory, as the packet filter's counts are.
  - **Admission:** at most `bot_transport_joins_per_tick` (50) token opens admitted a pass, the excess waiting, oldest
    first, for the next (as U28's waiters). This, not the buckets, protects the world (§5.5).
  - **Order:** its own batch per pass, sorted by username then arrival, shuffled on a stream of its own
    (`bot-login-order`).
  - **No bcrypt and no pause.** The token is checked in the store read that loads the account.
  - **Store calls:** the read and the claim, up to `bot_transport_store_calls` (16) in flight on the store's lanes
    rather than one at a time. The answers are applied in the batch's order, so a lockstep pass is as deterministic as
    the human lane's.
- **The checks** are `validate`'s, in upstream's order, but for:
  - the password test, which reads the token's verdict;
  - the per-IP player test, which reads the bot count (§5.3);
  - the per-IP login rate and the guesses, which a token open skips for the buckets (§4.6).
- **Joins:** both lanes' successes are held for the next tick, as every login's is. Within a tick the human lane's are
  answered first.
- **A reattach** (§3.10) counts as a join against `bot_transport_joins_per_tick`. It costs no claim and no load, but
  its first view is a joiner's.

The burst is what a user who restarts a whole swarm wants: 100 bots, or 600, back at once. The refill is what keeps a
churning swarm (bad connections, relog loops) from turning into a login storm. The numbers are the user's examples; they
are switches, to be set from §5.5 and the load test.

### 5.2 What is observable

| Who | Sees | Upstream |
|---|---|---|
| Other players | Up to 5 + 50 joins a tick on a world instead of 5. Each join is published as any (item-integrity §15.4), so nobody can tell which came by which wire | at most 5 a tick, the rest dropped (U28 waits instead) |
| The bot | A token open answered within a pass or two (50 ms live), not after the pass and bcrypt (214 to 244 ms on average at 6 logins a second, `docs/performance.md`). 100 bots in 2 ticks, 600 in 12 (7.7 s), then 10 a second | 100 in 20 ticks at best |
| A human logging in during a swarm's storm | Nothing: its lane, cap and bcrypt threads are its own | n/a |

The joins past upstream's cap are the observable part. **D-bot-logins** registers it (§10.1). A realm that wants the
authentic cadence sets `bot_transport_token_lane: off`, which sends token opens through the human lane: the bcrypt and
its pause skipped, the cap shared.

### 5.3 Caps

- **Per user:**
  - One session per account (design §8) and an allowance counted in accounts (default 100, users-and-accounts) already
    bound a user's online characters. No further cap is recommended.
  - When users exist, an optional `bot_transport_max_links_per_user` (default none) can stop one user holding many
    one-channel links.
- **Per link:** 256 channels (§3.8).
- **Per IP:**
  - A bot channel's player counts in a host's **bot** count, realm-wide as D-per-ip-realm counts, capped by
    `bot_transport_max_players_per_ip` (1,000).
  - It does not count in `max_players_per_ip` (10, `LoginRequest.java:248-252`). Otherwise a user with 100 bots could
    not log in their own client from home (`IP_IN_USE`). That is **D-bot-per-ip**.
  - `127.0.0.1` stays exempt from both, as upstream exempts it.
- **Per world:** `max_players` (2,000) as for any login. Worlds are dedicated to botting, so no slots are reserved for
  normal clients. A realm could add `bot_transport_reserved_slots` later.

### 5.4 Fairness with human logins

- Separate lanes and caps.
- bcrypt's two threads serve only the human lane. A swarm's password opens, after a password change, queue there
  among humans at the per-IP rate (2 a second from one host, about 50 s for 100) and the per-tick cap. It happens once
  per token's lifetime.
- The store's lanes are shared, and the bot lane's admission cap and calls in flight bound what it asks of them.

### 5.5 The real limit: join work, not token checks

A token check is a SHA-256 and a key lookup in a read the login makes anyway. What a join costs is everything else:

| Work | Where | Measured |
|---|---|---|
| bcrypt (cost 10), which a token removes | the two `Hashing` threads | 55 to 60 ms of CPU a login; 89 to 92% of the carriers' samples where the r4 ramps fell behind (`docs/performance.md`, the bench's logins) |
| The store's read | a store lane | the whole character's login read 1.44 ms (`docs/persistence-bench.md`); a login is two round trips, the read and the claim |
| The claim | a store lane, under the session lock | p99 157 ms in a 2,000-player login storm under the autosave (`docs/persistence-bench.md`, the storm) |
| Admission on the game thread (`Logins.takeJoins`, publication) | the world's tick, between ticks | 2.4 to 3.8 µs a call by JFR (`docs/performance.md`, change 5 of the third pass); the login notices, once 26 to 38 ms of every world's game thread a login at 2,000, are fixed (item 1, `7162cdf`) |
| The joiner's first view, and the appearance every viewer is sent of it | the next tick's update phase | not measured apart; the phase is about 110 ms at 2,000 crowded (`docs/performance.md`), about 55 µs a player a tick, and a first view sends the whole of what is in range |

The two costs that grow with a burst are:

- **The claim's latency.** With one call in flight it would cap the lane at a few logins a second at its p99. Hence 16
  in flight.
- **The joiners' first views in the update phase.** At an estimated 0.5 ms each (ten times a settled view, to be
  measured), 50 joins a tick add about 25 ms to a 640 ms tick on a crowded world.

So the proposed defaults are:

- **50 joins a tick** (78 a second): the world's ceiling, whatever the buckets allow.
- **A bucket of 600 refilled at 10 a second:** what one host or user may ask of it.

The load test (§10.4, run 7) measures the claim's p99 and the update phase's cost per joiner, and sets the three
numbers.

## 6. Engine integration

### 6.1 A transport that wraps a family (recommended)

Protocol-layer §8 says a new revision is a decoder, a generator, a view generator, a login and a profile. The bot
transport needs only the login:

- **Decoder, generators and profile:** the custom family's (10009 or 10010, its limits from OPEN) or the 235 family's.
- **Framing:** the 235 family runs on `Framing.CLEAR`.
- **The login:** OPEN and OPENED.
- **Recognition:** none, since the port is its own.

The alternative is a new protocol family with its own opcodes. It would split every parser and generator case, and the
differential tests that prove them, for no gain: the bots speak these families already.

### 6.2 The pieces

| Piece | Kind | Does |
|---|---|---|
| `net/BotTransport` | new, beside `SocketTransport` | Accepts links: the TCP port on the shared `Shard` threads; the WebSocket subprotocol through `WebSocketWire`; the TLS sniff. Runs the handshake, the demux, each link's pending batch, writer and zstd stream, the per-host link and handshake limits, and hands the sink `NetEvent`s for channels. Holds no game state |
| `net/BotChannel implements Connection` | new | One channel. Its ordinal comes from the counter every port shares; `hostAddress` is the link's. `write` appends DATA to the link's batch. `close`/`closeAfterWrites` send CLOSED after what was written. `plain`, `authentic` and `client` act on its own `FrameDecoder` |
| `login/BotLogin` | new | OPEN into a `LoginRequest` with a `Credential` (password or token), OPENED out, token minting and rotation, the bot lane's batch |
| `Logins` | changed | The second lane; `validate`'s password and per-IP tests as §5.1; a refusal answered through OPENED; `Session`s for channels made admitted, never through `PreLogin`'s admission, which counts connections per IP |
| `PacketFilter` | changed | The bot players' count per host apart from `playersCount`; the link as the unit of a connection count |
| `CharacterStore`, `PgCharacterStore` | changed | The token table; the account read with the token joined; password writes and bans delete tokens |
| `GameServer` | changed | `BotTransport.flushPoint()` after the update phase's flushes and after a login pass that wrote; the hold of a lost bot channel's player; the reattach (§3.10): the session moved, the login state sent, the views emptied, the interfaces ended |
| `Codecs` | changed | The 235 family's framing on a channel is `CLEAR` |
| `LoginHistory` | changed | The wire (`bot`) and the HELLO's `client` string, beside the WebSocket handshake facts it keeps today (`Wire.Handshake`) |

Nothing in `model/`, the content or the view changes.

### 6.3 The client's IP and the per-IP rules

- Every channel's `hostAddress` is its link's.
- The link's address follows `ClientAddresses` (D-trusted-proxies, branch `web-client`). Over WebSocket behind
  Cloudflare it is `CF-Connecting-IP` from a trusted peer. On the TCP port it is a PROXY header from a trusted peer, or
  the socket's peer.
- So a swarm on one link is one host to every per-IP rule. That is by design, and why §5.3 and §6.4 split the counts
  that one host with 100 characters would otherwise break.

### 6.4 Packet filters per channel and per link

| Rule | Unit | Note |
|---|---|---|
| `max_packets_per_second`, `packet_limit`, activity time-out, frame size, U5 stall | channel | upstream's, as each channel is a `Connection` |
| `max_connections_per_ip`, `max_connections_per_second`, `admit` | link | a link is one connection; channels are not counted |
| IP bans | link and every open | an open from a banned host is refused 11 (`ACCOUNT_TEMP_DISABLED`), as `validate` does |
| IP mutes | channel's player | upstream's, on the host |
| `max_logins_per_second`, password guesses | password opens | per host, upstream's |
| Players per IP | channel's player | the bot count (§5.3) |
| Flood ban (`network_flood_ip_ban_minutes`) | the whole host, as upstream (the user, 2026-11-30) | A channel past its packet rate is closed and its host banned for the minutes (`shouldAllowPacket(.., true)`, `GameServer`'s packet path; `RSCPacketFilter.java:344-377`): the link, its other channels and the owner's own client go with it. A ported bot sends what its client sent, so a flood is a bug in the bot |

Automated bans, upstream's naive flood ban among them, are to be re-evaluated later: with swarms on one host, one
buggy bot takes its owner's whole swarm and own client with it.

### 6.5 Recording and replay

The contract (design §2) holds per channel: each channel is a connection to the engine with its own inbound log.

- **Records:** CONN_OPEN (its ordinal), IN (its DATA payloads in order), DELIVER, CLIENT_CLOSE, OUT (its bytes as the
  engine wrote them, before batching and compression), OUT_FENCE, SERVER_CLOSE: everything a socket's connection
  records (record-replay §10.3).
- **Order:**
  - Within a channel, the order the link carried it.
  - Across channels, the link's order. Separate sockets have the network's order, which is no more fixed.
  - A lost link closes its channels in id order.
- **New records:**
  - `0x24 BOT_OPEN`: conn, link, username, version, credential kind, `want_token`, the limits and the OPENED status and
    code. The secret is left out.
  - `0x25 BOT_LINK`: link opened or lost, for the reader. A reattach is BOT_OPEN's flag, its old channel a SERVER_CLOSE.
  - A reader that does not know them keeps them as unknown records, as BUS's note says (§10.11).
- **Credentials in a replay:**
  - A password open replays as a custom login does today: the IT's test password is in the harness's account setup.
  - A token open replays because, under the test capability, tokens come from the keyed stream (§4.1). A recording's
    password open mints the same token in the replay, and its later token open matches.
  - A token minted before the recording began goes in META as (account, hash), and the replay seeds it.
  - Live recording stays as undecided as design §5 left it ("would need to handle passwords and chat").
- **The harness:**
  - `rrec verify --wire bot` replays any custom or 235 corpus with every connection carried as a channel of one link,
    the recorded login packet sent as a password OPEN.
  - Bytes after the login's answer are compared per connection. The login's code is compared with OPENED's.
  - The test hosts name a channel by (link client port, channel id) in `Transport.connectionFrom` and the fences.
- **pcap logging** (`want_pcap_logging`, `net/Pcap.java`) records a channel's player as any player's.

## 7. Compression

### 7.1 Measured gain

Four custom-client swarm recordings of the full corpus (`f2f862dbd-325012011-full.zst`, the reference's bytes, which
fastrsc's match by contract) were measured the same way:

- each connection's OUT bytes grouped by tick;
- compressed with zstd-jni 1.5.6 and flushed every tick;
- "per connection" is one stream for each connection, which is what per-socket compression could reach;
- "one link" is one stream of every connection's bytes behind a 3-byte header, which is what the bot transport does.

The tool was a scratch program over `rrec dump --type OUT,TICK_START --full`.

| Recording | Bots | Raw a tick (all bots) | Per connection, level 1 / 3 | One link, level 1 / 3 |
|---|---:|---:|---:|---:|
| `AgilityTrainerSwarmIT#gnome_swarm_100_laps_each` | 6 | 1,657 B | 19.1% / 18.3% | 7.6% / 7.3% |
| `VampireSlayerSwarmIT#ten_bots_concurrent_quest` | 10 | 306 B | 51.1% / 50.5% | 13.8% / 13.6% |
| `WatchtowerV2SwarmIT#five_bots_at_once_all_finish` | 5 | 439 B | 25.5% / 24.6% | 15.7% / 15.3% |
| `RuniteCyclerIT#a_crew_works_the_wilderness_pair_from_one_tile` | 40 | 9,555 B | 11.5% / 10.7% | 2.8% / 2.3% |

- **Bots together** see near-identical view updates, and one link sends 35 to 43 times fewer bytes than raw: 4 times
  fewer than per-socket compression.
- **Bots apart** (the quest) gain 7 times. Level 3 is worth 2 to 20% more than level 1 at about the same cost here.
- **Bandwidth:** the 40-bot crew's 9.6 kB a tick raw is 15 kB/s. Compressed it is about 0.4 kB/s, so 100 such bots
  need about 1 kB/s.

### 7.2 Its cost on the production host

- **Measured** with the link's own compressor (`BotZstd`, window 2^20, flushed each batch) by `BotZstdBench` (harness,
  `-Pfastrsc.botZstdCorpus=<dir>`): §7.1's four recordings, each carried as one link, every connection a channel and
  every tick a batch of real DATA frames ended by BATCH; the best of three passes on a fresh stream, on a build-pool
  builder (arm64, 8 cores; the dev box's i9-10900K measured the same bytes and CPU within 10% when idle):

| Recording | Bots | Raw a tick | Level 1 a tick | CPU a tick, level 1 | Level 3 |
|---|---:|---:|---:|---:|---:|
| `AgilityTrainerSwarmIT` | 6 | 1,723 B | 153 B (8.9%, 11x) | 4.1 µs | 8.6% |
| `RuniteCyclerIT`, the crew | 40 | 9,846 B | 296 B (3.0%, 33x) | 7.6 µs | 2.9% |
| `VampireSlayerSwarmIT` | 10 | 379 B | 58 B (15.4%, 6.5x) | 2.1 µs | 14.5% |
| `WatchtowerV2SwarmIT` | 5 | 485 B | 81 B (16.8%, 6x) | 2.3 µs | 16.5% |
| the four on one link | 61 | 3,900 B | 223 B (5.7%, 17x) | 5.2 µs | 5.3% |

- **Throughput:** about 1.4 GB/s on the crew's batches at level 1; its p99 of 43 µs a tick is its largest batches, a
  join's state (253 kB raw).
- **Estimated for the production host** (i5-6600K, 4 cores): at half that speed, 100 bots in a crowd (2.5 kB a player a
  tick, `docs/performance.md`, the crowded 2,000) are 250 kB a tick, about 0.4 ms of one link writer per 640 ms tick,
  0.06% of a core.
- **A full world** of 2,000 bots over 8 links of 256 is 5 MB a tick, about 8 ms a tick, 1.2% of one core. Compare the
  update phase's 110 ms at 2,000 (`docs/performance.md`).
- **Bandwidth:** the 7,800-bot load test's 101 Mbit/s through the tunnel would be about 3 Mbit/s at the crew's ratio and
  17 at the quests', as alike as the bots' views are.
- **Where it runs:** on the link's writer, off the game thread.
- **Memory:** a zstd stream with a 1 MiB window (`windowLog` 20, the most a client may be asked to hold) is about 1 to
  3 MB a link. That is an estimate, for the load test to confirm (§10.4). It is made at the link's first batch after
  WELCOME and freed when the link ends.

### 7.3 Required, and where it is not

- **Required on every remote link** (the user, 2026-12-02): a HELLO from any client address but a loopback one that
  does not offer zstd is refused with `ERROR(10)` (§3.3). The address is the transport's resolved one, so a link through
  the tunnel is judged by its `CF-Connecting-IP`, not by cloudflared's loopback peer.
- **Loopback may go uncompressed:** there (the load test on `127.0.0.1`, a sidecar beside the server) bandwidth is free
  and the CPU is not. The Java library's `Compression.AUTO`, its default, offers zstd only when the server's host is not
  a loopback address.
- **A loopback link that offers zstd is granted it,** as every link that offers it is: the load test's run 3 forces the
  offer (`Compression.ON`).
- **`bot_transport_compression: off`** grants zstd to no link and takes every host uncompressed, logged at boot. It is a
  switch for a fault in the compressor or a box short of CPU, which lifts the requirement rather than refusing every
  remote swarm, since a refused swarm only connects again. A client that offered zstd then reads WELCOME's capabilities
  0 and a plain stream, as the libraries do. Any other value than `required` and `off` refuses the boot.
- **Level** 1, set by `bot_transport_zstd_level` (-7 to 19). Level 3 saves 2 to 7% more bytes for up to a third more CPU on
  small batches (§7.2).
- **Window:** the client's `zstd_max_window_log`, capped at 20 (1 MiB). The Java library offers 20.
- **Over WebSocket** a bot link's upgrade is granted the `permessage-deflate` a browser offers, within
  `bot_transport_max_deflate_links` (§12.9): the browser client's link has no zstd, and that is its compression. A link
  whose HELLO is then granted zstd sends nothing deflated and lets its compressor go: deflate over a zstd stream only
  costs. A launcher's or a runner's session still needs zstd from afar: a browser tool needs a zstd decoder of its own,
  as a WebAssembly build of zstd, or a loopback server.
- **The client's guard** (`bot-link`'s `ZstdIn`): the decoder holds at most the window it offered, so a frame asking
  for more ends the link; what it decodes is handed to the frame reader 64 KiB at a time, and the reader ends the link
  at any frame head past `max_frame`, so a small piece that decodes to a great deal is never held whole.

## 8. Client porting

### 8.1 The four clients

The survey's findings are in the table; file paths are in each repository.

| Client | Family | Login and framing | Bots a process | Seam | Port | Bots on one link |
|---|---|---|---|---|---|---|
| IdleRSC (`idlersc/client/src/main/java/orsc/`) | custom 10009 (`Config.java:21`) | plain password, no session id, RSA or ISAAC (`mudclient.java:14461-14700`); u16 frames (`Network_Base.java:86-117`, :144-199) | 1 (statics in `mudclient`, `Main.java:94`) | `Network_Socket`, final, behind `PacketHandler.clientStream` (`PacketHandler.java:33`, :124-130) | **sidecar**: point IdleRSC at it, no change. In-process would be 150 to 250 lines for one bot a link | every IdleRSC on the machine, through the sidecar |
| APOS (`APOS/`) | authentic **234** (`fa.d` in `lib/rsclassic.jar`), the 235 family | RSA with the Uranium key injected (`Extension.java:47-48`), ISAAC, all inside the obfuscated `b`/`da` | 1 (`Extension` and `LoginListener` singletons) | none outside bytecode patches | **sidecar** with its own key pair: the session proxy's authentic code (`AuthenticClients`, `AuthenticLogin`, `Isaac`, `AuthenticFrames`) decrypts, strips ISAAC and passes the 234 bodies as a 235 channel on Radium, or translates them to custom on Kimchi as it does today. APOS changes only its modulus line, as the proxy's README already says | every APOS on the machine |
| Plutonium (`plutonium/`) | custom 10010 | reads a 4-byte session id, RSA password and details (`client.go:1201-1313`); u16 frames (`packet.go:100-110`); one `conn.Write` per packet (`client.go:1319-1340`) | many, goroutines per account (`runAccounts`, :493-505) | `client.conn net.Conn` (`client.go:50`) | **in-process** with the Go library: a channel is a `net.Conn`. About 30 lines in `login()` (no session id, no RSA: an open), the dial in `runClientLoop`, and the library in `go.mod`. Per-packet writes are coalesced by the library | every account of the process, per world |
| The runner (`headless-bot-java`, `game-client` in `rsc-map-renderer`) | custom 10010 | session id, RSA (`BotSession.loginWithRetry`, :437-486; `LoginPacket.build`); u16 frames (`RscPackets`, `Connection.readerLoop`); write and flush per packet | all accounts in one JVM, virtual threads (`SwarmRunner`) | `core/net/Connection`, final | **in-process** with the Java library. An interface from `Connection` (about 40 lines), the channel behind it (about 150 with the library), an open in place of `loginWithRetry` (about 60), `LockstepAcks` keyed by channel rather than server port (about 30), configs from WELCOME. Targets upstream keep today's sockets and exits | every account of the JVM, per world |

Login codes need no mapping: OPENED's `code` is the family's, and each client's existing ladder handles it (Plutonium
`client.go:1265-1311`, the runner `LoginResponse.of`). One exception: the runner registers on 3. Against fastrsc it
must not, since registration is the website's, and TOKEN_REJECTED never reaches it as 3 while it holds the password.

### 8.2 The reference libraries

Java (`bot-link`, an open module beside `game-client`) and Go (`botlink`) offer the same surface:

```java
BotLink link = BotLink.connect("host", port, BotLink.Options.defaults()
        .client("runner/1.0").tokens(TokenStore.file(path)).compression(true));
Channel ch = link.open(Open.custom(10010, "Alice").password(pw).wantToken(true).limits(limits));
Opened r = ch.opened();        // status, upstream code
InputStream in = ch.in();      // the family's frames, as a socket's input stream
OutputStream out = ch.out();   // held until the batch ends
link.onBatch(seq -> stepScripts());
```

```go
link, err := botlink.Dial(ctx, "host:port", botlink.Options{Client: "plutonium/1.4",
    Tokens: botlink.FileTokens(path), Compression: true})
ch, res, err := link.Open(ctx, botlink.Open{Version: 10010, User: u, Password: p, Limits: lim})
// ch is a net.Conn: Read, Write, Close, SetDeadline
```

What the libraries do:

- **The link:** preamble, HELLO, TLS, zstd decompression, heartbeats.
- **Reconnects:** a lost link is dialled again with backoff and every channel reopened at once, so each reattaches
  within the hold (§3.10). CLOSED reason 3 (taken over) is reported and never reopened on its own.
- **Logout:** `logout()` sends the game's logout packet, for an instant departure; `close()` alone is a lost connection,
  held.
- **Tokens:** a token file (mode 0600, account to token), the fallback from TOKEN_REJECTED to the password, and saving
  rotated tokens.
- **Opens:** paced under the link's limits from WELCOME, retried on 4 and THROTTLED.
- **Writes:** coalesced into one write a tick, sent when the server's BATCH arrives or 5 ms after the last write.

Estimated size: about 1,000 lines of Java and 800 of Go, with tests against a fake server and the live one.

### 8.3 The sidecar: the session proxy

The sidecar serves clients that cannot change: one bot per JVM, or an obfuscated client. It is the user's session
proxy (`rsc-map-renderer` `session-proxy-core`), which must stay compatible with upstream OpenRSC. It gains the bot
transport besides.

- **Locally,** as today: it listens on loopback for stock clients (custom 10009 and 10010; authentic 233 to 235 with
  its own key pair), answers their session id and configs itself, and holds several clients per account, `::pause`
  and the map.
- **Toward upstream OpenRSC,** as today: one socket per account, in upstream's protocol.
- **Toward a fastrsc world** with the bot transport: one link per world, each account a channel on it. The custom
  frames pass as they are; an APOS session's 234 bodies pass as a 235 channel where the realm takes it (Radium), or
  are translated to custom as the proxy already does (Kimchi).

## 9. What is published and what stays private

| Part | Where | Open |
|---|---|---|
| The server side: transport, login, tokens | fastrsc | with fastrsc, AGPL-3.0 (the world map's licensing note) |
| The wire's spec | this document's §3, and the libraries' READMEs | open |
| `bot-link` (Java), `botlink` (Go) | `rsc-map-renderer`, published as today (subtree to `swazrgb/rsc-map-renderer`) | open, MIT (the user, 2026-11-30), so GPL bots and others can take them |
| The session proxy, the sidecar of §8.3 | `rsc-map-renderer` `session-proxy` | open; upstream's protocol as today, and the bot transport besides |
| The runner's port, scripts, `BotState`, the swarm, the private daemon and its exits | `headless-bot-java` | private, as the OSS boundary has it (`BotState` is the line) |
| Plutonium's port | offered to Plutonium as a patch | Plutonium's |

**The session proxy under this plan.** It stays compatible with upstream OpenRSC (the user, 2026-11-30), and speaks
the fastrsc bot transport besides.

- **The seam** is the core's `Upstream` interface (`Upstream.java:15-43`), which returns a `Socket` today. It becomes a
  session link with two implementations:
  - upstream's socket, as today;
  - a channel on a bot-transport link, through `bot-link`.
- **The target world picks the link:** a fastrsc world with the bot transport, or any other OpenRSC world.
- **The open build keeps the OSS rule:** no proxies, SOCKS or exits in its code (the user's rule for the open proxy). Exits
  stay in the private daemon, which plugs into the same seam.
- **Where it may dial** follows today's settings. Today the open build's `World` list is upstream's Uranium and
  Coleslaw; fastrsc's worlds join that list.

## 10. Deviations, switches and tests

### 10.1 Rows to register

| Id | Title | Upstream | fastrsc |
|---|---|---|---|
| D-bot-transport | A realm can serve a bot transport: many characters on one connection, logged in by game password or a session token | One connection per character on the game or WebSocket port, its login one of five paths (protocol-layer §6), credentials on every login; no token | With `fastrsc_websocket: true`, §3 and §4. Every channel is played as a socket's connection; off, as upstream |
| D-bot-logins | Token opens are admitted in a lane of their own, past `max_logins_per_server_per_tick` | At most the cap's logins a pass, the rest dropped (`LoginExecutor.java:64-69`, `:131-137`) | §5.1: token opens rated by per-host and per-user buckets, up to `bot_transport_joins_per_tick` admitted a pass beside the cap's logins; `bot_transport_token_lane: off` sends them through the one lane |
| D-bot-per-ip | A bot channel's player counts against a per-host bot cap, not `max_players_per_ip` | `max_players_per_ip` counts every player of a host (`LoginRequest.java:248-252`) | §5.3 |
| D-bot-reattach | A bot channel's lost player is held, and a bot open for a player still in the world reattaches to it | A lost connection's player is asked to leave at once, or once it can (`RSCConnectionHandler.java:137-151`, `UnregisterRequest.java:44-71`); a login of an account in the world is refused (`LoginRequest.java:244`, U1) | §3.10: held as a silently cut connection's player, to the activity time-out; an authenticated bot open for it, or for a stalled bot channel's player, takes it over and is sent the full login state with its views emptied; a logout never held; normal clients as upstream |

- Each row's `bot` column: "plays: the runner and Plutonium against fastrsc open their accounts as channels of one link
  a world; against upstream, unchanged".
- Sites are `net/BotTransport`, `login/BotLogin`, `Logins`, `GameServer` and `PacketFilter`, each marked "a deliberate deviation
  (design §2, D-bot-…)".

### 10.2 Switches

Realm conf, `fastrsc:` section; the port in the realm's `.properties` per world.

| Key | Default | Our deployment |
|---|---|---|
| `fastrsc_websocket` | off (upstream) | on, Radium and Kimchi |
| `bot_transport_port` | none | per world |
| `bot_transport_websocket` | on when `fastrsc_websocket` | on |
| `ssl_server_cert_path`, `ssl_server_key_path` | upstream's keys, which the WebSocket port reads; without both the bot port does not start, as the WebSocket listener does not (protocol-layer §9, Decided by the lead), unless it listens on loopback alone | the bot port's hostname's certificate (§3.12) |
| `bot_transport_versions` | 10009, 10010, 233 to 235, those the realm's login takes | Radium: 10009, 233 to 235; Kimchi: 10009, 10010 (Coleslaw's conf takes any custom version) |
| `bot_transport_compression`, `bot_transport_zstd_level` | `required` (`off` for none, §7.3), 1 | the same |
| `bot_transport_max_channels` | 256 | the same |
| `bot_transport_opens_in_flight` | 32 | the same |
| `bot_transport_token_lane` | on | on |
| `bot_transport_open_burst`, `bot_transport_open_refill` | 600, 10 a second (per host; per user once users exist) | from the load test |
| `bot_transport_joins_per_tick` | 50 | from the load test |
| `bot_transport_store_calls` | 16 | the same |
| `bot_transport_max_players_per_ip` | 1,000 | the same |
| `bot_transport_queue_kib_per_player` | 64 (a link's queue bound a channel, never less than 4 MiB); `bot_transport_max_queued_mib`, its predecessor, refuses the boot | the same |
| `bot_transport_hold_seconds` | removed, refuses the boot: the hold is the world's 30 s activity time-out (§12.6) | |
| `bot_transport_max_links_per_ip` | 4 | the same |
| `bot_transport_handshakes_per_ip` | a bucket of 4, refilled at 1 a second | the same |
| `bot_transport_handshakes_per_second` | 50 for the JVM | the same |
| `bot_transport_max_pending_per_ip` | 2 links before WELCOME | the same |
| `bot_transport_heartbeat_seconds` | 15 | the same |
| `bot_transport_token_idle_days`, `_max_days`, `_rotate_days`, `_per_account` | 30, 180, 7, 8 | the same |

A key that names nothing, or a value out of range, refuses the boot (exit 2), as `staff_command_*` keys do.

### 10.3 Tests

- **Wire (unit):**
  - `BotFramingTest`: varint heads and lengths at every edge, the frame limit, malformed and truncated frames.
  - `BotHandshakeTest`: preamble, HELLO and WELCOME, capabilities, TLS sniff, the WebSocket subprotocol beside
    `binary`.
  - `BotZstdTest`: a stream flushed per batch, the window cap.
- **Channels as connections:**
  - `BotChannelTest`: ordinals, `hostAddress`, close against `closeAfterWrites`, a lost link closing channels in id
    order, DATA before OPENED refused.
  - `BotTransportLiveTest`:
    - a custom client and a 235 client on one link each get the same frames as over TCP;
    - a logout, a kick and a packet past the rate each end the channel and leave the link;
    - a link that never reads is dropped past the bound, and its players leave as lost.
- **Equivalence:**
  - `rrec verify --wire bot` over the custom stock corpus and the 235 corpus, every connection a channel of one link:
    CLEAN, SAVED compared.
  - The same over the full IT corpus's swarm files (§7.1's four and the rest).
- **Logins:**
  - `BotLoginLiveTest`:
    - a password open mints a token;
    - a token open joins with no bcrypt (the `Hashing` count unchanged);
    - TOKEN_REJECTED for unknown, expired, revoked and another account's tokens;
    - rotation, the 24 h overlap and the eight-token eviction.
  - `BotLanesLiveTest`:
    - a storm of 300 token opens never delays a human login past its usual pass;
    - joins per tick stay within both caps;
    - a bucket emptied answers THROTTLED with its refill time, and a refused open gives its token back;
    - `bot_transport_token_lane: off` takes one lane.
  - Revocation: the in-game password change, the store's write from the website and staff tools, a ban and "log out
    everywhere" (which logs out) each leave no token.
- **Filters:**
  - `BotFilterTest`: the per-channel packet rate and `packet_limit`;
  - a link's heartbeats never refresh a character's activity (the 30 s time-out still fires);
  - bot players do not count in `max_players_per_ip`;
  - a channel past its packet rate is closed and its host banned, the link and the host's game-port connections with it, as upstream.
- **Reconnect:**
  - `BotReattachLiveTest`:
    - a link cut and reopened within the hold reattaches every channel: no logout, no final save, no join; the players'
      digests as an uncut run's but for the stand-still;
    - a reattached client is sent the full login state and, next tick, every mob, scenery and item in range as new;
      a fresh client with no state plays on from it;
    - the old channel still open is taken over (CLOSED reason 3), and the library does not reopen it;
    - an open trade, duel, bank, shop or menu ends as the design says; combat, poison and prayers run on;
    - past the hold, the players leave as lost; a fighter is reattached until its fight lets it leave;
    - a logout packet departs at once (or "can't logout" in combat), never held; a reopen while departing is refused 4,
      then logs in;
    - a game-port client's player is refused 4 to a bot open, and a bot channel's player to a game-port login.
- **Misuse:**
  - `BotLimitsTest`: a fifth link from a host, a third pending one, a handshake past the host's or the JVM's bucket are
    each closed before TLS, with no handshake work; one link per bot is refused with ERROR 6's text.
- **Register:** `DeviationsTest` over the four rows' markers, sites and tests.
- **Libraries:** Java and Go against a fake server (framing, pacing, token file, fallback, reconnect and reattach) and against a live
  fastrsc in CI.

### 10.4 The 100-bot load test on the production host

- **Where:** on the production host, the generator and the server on the box, every byte over `127.0.0.1` (never the WAN: the
  bench box's rule).
- **The generator:** the `load` module gets `--wire bot`. Its `Client` reads and writes a channel instead of a socket,
  one link per world. The rest is as today: `Population`, `Mix`, `Crowd`.
- **Runs**, on one Kimchi world, 30 minutes each:
  1. 100 bots in one crowd, `--wire tcp` (100 sockets), as the baseline.
  2. The same, `--wire bot`: one link, zstd off.
  3. The same, one link, zstd level 1 (the client forced to offer it on loopback).
  4. 1,000 bots: ten links of 100, then one link of 1,000 with `bot_transport_max_channels` raised.
  5. Run 3 with the link killed every 5 minutes: reopened within the hold (reattach), and after it (a relog storm).
  6. Run 3 with a human-paced TCP login every 2 s throughout, and a token storm of 300 opens.
  7. The join cost: 2,000 bots settled in one crowd, then bursts of 10, 25, 50 and 100 token opens a tick with
     `bot_transport_joins_per_tick` and the buckets raised, to price a join (§5.5).
  8. Run 3 over TLS (forced on loopback for the test), against run 3 in the clear.
  9. A handshake flood: 1,000 TLS connects a second from many loopback addresses, against the per-host and JVM
     buckets; the world's tick and the swarm's links unharmed.
- **Measured:**
  - the game thread's update and flush phases, a tick's p50 and p99;
  - the shard thread's CPU;
  - writes a tick (expected 1 a link against 100);
  - bytes a tick on the wire;
  - compressor CPU a tick and RSS a link;
  - 100 token opens, from first to last join (expected 2 ticks at 50 a tick);
  - in run 7, the game thread's time a joiner (admission, and the update phase's extra for its first view and its
    appearance to its viewers) and the claim's p50 and p99, by burst size: these set `bot_transport_joins_per_tick`,
    the burst and the refill;
  - in run 8, the TLS handshake's CPU and the writer's CPU a tick against the clear run;
  - the storm's relog time;
  - the human logins' answer latency, with and without the storm.
- **Pass:**
  - the bot wire's tick p99 no worse than the TCP baseline's beyond run-to-run noise;
  - one write a link a tick;
  - in a lockstep twin of run 1 against run 2 under one seed, every character's game bytes identical;
  - human login latency unchanged by the storm;
  - reopened within the hold, no character logs out over the cuts.

## 11. Decided, and what is left

The user's answers (2026-11-30) to the first draft's questions:

1. **Token logins** are rated by a token bucket, per user and per host, its numbers switches. The world is protected by
   a cap on joins a tick, set from the measured join cost (§5.1, §5.5).
2. **TLS is required** on the bot port, with plaintext only on loopback, for tests (§3.12).
3. **Reconnecting** has no resume protocol: an authenticated bot open for a player still in the world reattaches to it,
   with the full login state sent again; a lost bot channel's player is held for 15 s; a logout is instant; normal
   clients as upstream (§3.10, D-bot-reattach).
4. **Flood bans** take the whole host, as upstream's. Automated bans are to be re-evaluated later (§6.4).
5. **One world a link,** since a link per realm would lock in one JVM per realm (§2).
6. **MIT** for the client libraries (§9).
7. **The session proxy** stays compatible with upstream OpenRSC and speaks the bot transport besides (§8.3, §9).

Left open:

- **The certificate** for the bot port's hostname (§3.12): Let's Encrypt by DNS-01 is the likely one.
- **DDoS protection** for the direct TCP port (§3.13), with the hostname.
- **The bucket's and the joins' defaults,** from the load test's run 7 (§10.4).

## 12. As built

The server side runs behind `fastrsc_websocket` (off unless set), so a world without it is as before. Classes:
`net/BotTransport` (one a JVM, shared by its worlds through `WorldHost.botTransports`: accepting, the session checks,
per-host caps and buckets, opens, the reattach lookup; `BotTransport.World` a world's handle on it), `net/BotLink` (one
link's reader, writer and a batch per world), `net/BotChannel` (a channel as the world's `Connection`), `net/BotWire` (the codec), `net/BotSettings`
(the switches). The deviations are D-bot-transport, D-bot-reattach, D-bot-per-ip, D-browser-link (§12.9) and
D-ws-bot-links-only (`docs/deviations.tsv`); D-bot-logins is not built (§12.5).

### 12.1 Wires

- **WebSocket**, the public one: the world's WebSocket port and its `ws_server_path`, with the subprotocol
  `fastrsc-bot.1`; a client offering `binary` gets the game wire as ever, unless `upstream_websocket: false` refuses it, 403
  (D-ws-bot-links-only). Through the website's tunnel a world's link is
  `wss://<site>/ws/<world>`; any world of the JVM serves the JVM's link. Cloudflare terminates TLS: a link
  from a trusted proxy (`trusted_proxies`, D-trusted-proxies), over TLS, or from loopback is taken; any other is answered
  ERROR 9. The client's address is the one `ClientAddresses` names (`CF-Connecting-IP`). A client's WebSocket message is
  at most 65,536 bytes (the port's frame limit); the server's batches go as messages of at most 256 KiB, compressed
  first when zstd is granted. A bot link is granted `permessage-deflate`, never `deflate-frame`, within
  `bot_transport_max_deflate_links`, until zstd is granted (§12.9). With `fastrsc_websocket` on, every WebSocket
  of the port is opened (its upgrade read) before the world sees it, as a trusted peer's already is.
- **TCP**, `bot_transport_port` (0, none, unless set), one a JVM: the first world to boot with it listens, every world
  of the JVM is served there, and a world naming another port is warned of in its log. TLS sniffed on the first five bytes, with the WebSocket port's
  certificate (`ssl_server_cert_path`); plaintext from loopback alone, else ERROR 9. No PROXY header is read here.

### 12.2 Frames as built

§3.2's framing, preamble `F R B T 02`, and these payloads (`uv`, `str`, `bytes`, `u8`, `i64` as §3):

| Type | Name | Payload |
|---|---|---|
| 0 | HELLO | `str client`; `str session` (the launcher's session token, `docs/launcher.md` §4, or the browser client's token, §12.9); `uv capabilities` (bit 0 zstd; absent is 0); `u8 zstd_max_window_log`, with bit 0 alone |
| 1 | WELCOME | `uv protocol` (2); `uv capabilities` (bit 0 when zstd is granted); `str realm`; `uv count`, then `uv world` each (the JVM's worlds); `uv max_channels`; `uv max_frame`; `uv opens_in_flight`; `uv heartbeat_s`; `uv hold_s` (30, the activity time-out: the most a lost channel's player stays with no packet); `bytes configs` (the configs frame as the custom config request is answered: u16 length, opcode 19, body) |
| 2 | OPEN | `uv channel`; `uv world`; `uv version`; `str username`; `i64 uid`; `bytes limits` (the custom login's, `LoginPacketHandler.java:509-535`; read for a custom version alone); optionally `uv flags`, bit 0 reattach only (§12.3) |
| 3 | OPENED | `uv channel`; `u8 status`; `u8 code`; `uv retry_after_ms` |
| 4 | CLOSE | `uv channel` |
| 5 | CLOSED | `uv channel`; `u8 reason` (0 server, 1 answer to CLOSE, 2 link rules, 3 taken over) |
| 6 | BATCH | `uv seq` |
| 7, 8 | PING, PONG | `uv nonce` |
| 9 | ERROR | `uv code`; `str text` |

- **The link is its session's user's** (`docs/launcher-tunnel.md` §6). HELLO's token is checked before WELCOME: one
  unknown, lapsed or revoked is `ERROR 11`. It is checked again once a minute, and after an open answered NOT_YOURS: a
  link whose token no longer opens anything is signed out. Each of its channels' players is sent an ordinary logout
  request and its connection closed two ticks on (D-self-service-logout); once each of those channels has closed, the
  logout (or, in a fight, the refusal) and its CLOSED written, the link ends with `ERROR 11`, or after 5 s with a world
  that never closed one. It waits neither for a fight nor for the unregister. An OPEN meanwhile is answered NOT_YOURS. A preamble naming another protocol is `ERROR 2`.
- **One link per JVM** (§12.1): WELCOME names the JVM's realm and worlds; the configs are its lowest-numbered world's,
  a JVM's worlds being one realm's. That world's hooks also serve the session checks, its log the link's lines and
  its TLS context the port; the first world to attach gives the transport its switches (§12.7). A world that boots on the JVM after WELCOME takes opens all the same.
- **OPEN carries no credential.** Its character opens only if it is an account of the link's user, in the realm of
  OPEN's world: the world's login takes the session token in the password's place, which a channel's login alone
  looks up as a token (D-bot-transport); a socket's never does.
- **OPENED's statuses:** 0 OK; 1 REFUSED; 2 NOT_YOURS (code 3); 3 BOT_LIMIT; 4 THROTTLED; 5 NOT_TAKEN (a version of
  no family, code 5); 6 NO_WORLD (a world not on this JVM). `code` is the byte the family's login answers with: the
  0x40 codes from 233 and for the custom family, `translateNewToOld`'s from 93 to 204, its retro table below 93
  (`RegisterLoginResponse.java:29-119`). OK's code is the family's success: 64 and up, or 0. The bytes a family's login
  sends before its code (93 to 177: `00`; below 93: `00 00`) and its session id are not sent: they are the launcher's.
- **ERROR's codes** are §3.11's, and 11 the session token rejected.

DATA or CLOSE crossing the server's CLOSED is dropped (§3.6). With zstd granted (§3.3), every server byte after WELCOME
is one zstd stream, never ended, flushed at the end of each batch on the link's writer thread, never the game thread;
the queue bounds of §3.8 count the uncompressed bytes. A batch holds one world's frames: the link flushes after each
world's update phase, and between ticks 5 ms after a world's first write; a frame of no world (WELCOME, PONG, PING, an
OPEN refused before any world) goes in a batch of its own. A refusal the world answers 7 (the host's logins a second) is
THROTTLED with 1000 ms. A channel's login is never held to `login_reads_per_second`: it has no RSA block to decrypt, and
the open buckets bound its opens.

#### Inside a channel, by family

OPEN's version picks the family (`ClientProfile.Family.of`), and with it the decoder, the generators and the profile,
unchanged. After OPENED OK each direction carries the family's frames, none ciphered:

| Versions | Family | Frames both ways |
|---|---|---|
| 10001 to 19999 | custom | server to client a u16 length counting itself and the opcode; client to server a u16 counting the opcode and payload; then the opcode and payload (`Codecs.Framing.CUSTOM`). The join's first frame is the configs |
| 233 to 235 | 235 | the authentic frame, its opcode in the clear (`Codecs.Framing.CLEAR`): a length of one byte below 160, else two (`160 + n / 256`, `n % 256`), counting the opcode; under 160 the payload's last byte travels before the opcode |
| 196 to 203 | 196 to 203 | as 235 |
| 115, 140, 177 | 115 to 177 | as 235, the family's own framing |
| 38 to 40, 69 | 38, 69 | a u16 length counting the opcode, the opcode, the payload (`Codecs.Framing.U16`), the family's own framing |

What the ISAAC families (196 to 235) send ciphered on a socket goes in the clear here; nothing else of a frame differs.
The launcher keeps each client's ISAAC and framing at its end (`docs/launcher-tunnel.md` §4).

### 12.3 An open

1. The link's checks, in order: a second OPEN of an open channel id is ERROR 3; a version of no family NOT_TAKEN 5; a
   world not on the JVM NO_WORLD 24; past `max_channels` BOT_LIMIT; a name that sanitizes empty NOT_YOURS; past the
   link's opens in flight THROTTLED (50 ms); the host's open bucket empty THROTTLED (its refill time); a world taking
   public clients alone and a link from an operator-local address REFUSED 8.
2. **Reattach:** the account's newest channel on that world, joined, not leaving, of the same family, opened by this
   same session, is taken up (§3.10, §12.6). An OPEN flagged reattach only that finds none is REFUSED with the family's
   code for an unsuccessful login, never 4: a reopen after a lost link whose player is gone, the JVM restarted or the
   activity time-out past, as a direct client's connection would have ended (`docs/launcher-tunnel.md` §13).
3. Past the host's bot channels (`bot_transport_max_players_per_ip`) BOT_LIMIT.
4. Else a new channel of that world: the world is told of a new connection, then read the custom login packet of the
   plain mode with OPEN's version and the session token in the password's place, whatever the family; its decoder then
   reads the family's frames (§12.2). The world's login takes it as any login, but for a bot channel: the session alone
   opens it (the login read's token lookup, a channel's alone), and with it any account of the session's user in the realm;
   one that opens nothing is answered 3 with no bcrypt, no former name's password tried, no guess counted and no account
   made; `max_players_per_ip` neither tests nor counts it (D-bot-per-ip); the packet filter does not count it as a
   connection and it is sent no session id. The login records the session as the one that opened the character
   (`game_sessions.token_hash`), so revoking the session logs it out (`Launchers.revoke`, D-self-service-logout). The answer the world writes becomes
   OPENED, in the family's code, and every byte after it DATA.

**Where it meets the launcher:** the session token is a `launcher` or `runner` row of `session_tokens` (`docs/launcher.md`
§4); HELLO takes any token `SessionTokenRows.kind` finds unexpired, and each open is the login's token lookup
(`SessionTokenRows.OPENS`), so a token that opens nothing opens no channel. A `browser` row minted for a website session
signs a browser link in (§12.9).

### 12.4 Tokens for tests and load tests

`AccountsCli <config> tokens <names file> --out <file> [--days <n>]` mints a token for each account named, of the
browser kind with no website session and every realm, valid the days given (30) and as long again after each use, into a
file of `name<TAB>token` lines readable by its owner alone; no token is printed. The live test mints its own with SQL.

### 12.5 Not built, or built otherwise

- **No in-protocol minting, rotation, label or 8-token bound** (§4.1 to §4.3): superseded by the token-only decision.
- **No bot lane** (D-bot-logins, §5.1): a token open takes the one login lane, `max_logins_per_second` and
  `max_logins_per_server_per_tick` as any login, with no bcrypt (§5.2's `bot_transport_token_lane: off`). The host's open
  bucket and the link's opens in flight rate them before the world.
- **No 204 channel:** 204 is no family's (`ClientProfile.Family.of`), so its OPEN is NOT_TAKEN.
- **Bot players per host are counted per JVM,** not realm-wide; a reattach from another host keeps the first host's
  count.
- **IP bans** are the login's (answered 11), not checked at accept.
- **Holds and the reattach run on wall time**, not game ticks, and are not recorded: no BOT_OPEN or BOT_LINK records
  (§6.5), as nothing replays a bot link.
- **The login history** marks a channel as the WebSocket handshake facts do, its User-Agent `fastrsc-bot <client>`.
- **Flush points:** one batch a link and world after that world's update phase; between ticks (login answers,
  logouts) 5 ms after the world's first write.
- **Metrics:** every world of a JVM reports the JVM's link totals.

### 12.6 The reattach as built

§3.10 as designed, with the hold in the transport: a lost link's joined player, or one whose channel was dropped past its
4 MiB queue, gets no lost-connection event, as a world whose client's connection was cut where it sees nothing gets
none; its writes are dropped, and it leaves by the world's rules, the 30 s activity time-out
(`GameStateUpdater.java:116-118`) or a logout, whose close ends the channel. There is no timer of the transport's. An open that takes it up asks the world,
between ticks, for: the trade, and a duel not yet fought, declined; a menu, the bank and a shop closed; what waited for
the old client dropped; the configs frame and `WorldEntry.send` (the join's login packets); the view emptied
(`PlayerView.reset`, the player's own appearance included); a sleeping player's sleep screen again with a new word; the
activity time reset. A player leaving or gone is not taken up: the open is answered REFUSED 4 and the client tries again.

### 12.7 Switches

Realm conf or a world's overrides; a JVM's transport takes the switches of the first world to boot with it:

| Key | Default |
|---|---|
| `fastrsc_websocket` | false (`bot_transport`, its former name, refuses the boot) |
| `bot_transport_port` | 0 (none) |
| `bot_transport_max_channels` | 256 |
| `bot_transport_opens_in_flight` | 32 |
| `bot_transport_open_burst`, `bot_transport_open_refill` | 600, 10 a second (per host) |
| `bot_transport_max_players_per_ip` | 1,000 (per JVM) |
| `bot_transport_max_links_per_ip` | 4 |
| `bot_transport_max_pending_per_ip` | 2 |
| `bot_transport_handshakes_per_ip`, `bot_transport_handshakes_per_second` | 4 (refilled at 1 a second), 50 (TCP port) |
| `bot_transport_hold_seconds` | removed: the boot refuses it |
| `bot_transport_heartbeat_seconds` | 15 (a link silent three times as long is closed) |
| `bot_transport_queue_kib_per_player` | 64 (a link's bound: this a channel, never less than 4 MiB) |
| `bot_transport_exempt_hosts` | none (127.0.0.1 always): hosts held to no per-host cap or bucket: an exempt host's links, opens and bot logins have no cap a host or a second, only each link's own (channels, opens in flight); `max_logins_per_second` still answers its logins, as it does every host's |
| `bot_transport_compression` | `required`: zstd required of every link but loopback's, granted to every link offering it; `off`: granted to none, every link uncompressed (§7.3) |
| `bot_transport_zstd_level` | 1 (-7 to 19) |
| `bot_transport_max_browser_links_per_ip` | the world's `max_connections_per_ip` (20): a host's browser links (§12.9), counted apart from `bot_transport_max_links_per_ip` |
| `upstream_websocket` | true: false refuses every WebSocket upgrade but a bot link's, 403; needs `fastrsc_websocket` (`ws_bot_links_only`, its former inverse, refuses the boot) |
| `bot_transport_max_deflate_links` | 1,000 (per JVM): the bot links granted `permessage-deflate` at once, about 300 KB off the heap each; past it a link's upgrade grants none (§12.9); 0 grants it to none |

### 12.8 Tests

`BotWireTest` (varints, frames, the login packet an OPEN becomes, every family's framing on a channel, the switches, the removed
`bot_transport_max_queued_mib` refused, the compression switches and which hosts must compress); `BotZstdTest` (WELCOME
plain then one stream each batch decodes whole, the window capped at 2^20, a remote HELLO offering no zstd refused
ERROR 10, loopback taken plain or compressed, `off`, a window below 10); `BotLinkQueueTest` (a channel past 4 MiB dropped alone as lost, CLOSED with
link rules, the link playing on; a link past 64 KiB a channel dropped with every channel; a link of two channels
holding 4 MiB, its floor); `BotLinkWorldsTest` (WELCOME naming two worlds, each world's frames flushed at its own
flush point, two worlds' game threads writing at once never sharing a batch); `BotLinkWorldsLiveTest` (two worlds of
one JVM booted as a deployment: one link opening a 235 channel on one and a 69 and a custom channel on the other, each
logging in and exchanging packets, another user's character NOT_YOURS, a bad session ERROR 11, protocol 1 ERROR 2, the
session revoked logging out its characters on both worlds and ending the link); `BotTransportLiveTest` (a live world:
TCP and WebSocket links, session opens and refusals (another user's, no such name, no world, no family), 235, 177 and
69 channels joining and logging out in their own frames, a bad session ERROR 11, protocol 1 ERROR 2, a takeover, a reattach only reopen taking the held player up, a logout whose CLOSED the
client's DATA and CLOSE cross with the link's other channel playing on, a lost link's player leaving at the activity
time-out on the tick a silent direct client does, then a reattach only reopen of it refused, the per-host link and bot
caps, DATA on an id never opened, a remote client through a trusted proxy refused without zstd and played through it
with); `AccountsCliTest#tokens_are_minted_into_a_file_only_its_owner_reads`;
`BotZstdBench` (§7.2, with `-Pfastrsc.botZstdCorpus`); `BotLinkWorldsLiveTest#a_browser_link_plays_its_character_deflated_and_ends_with_the_website_session`
(§12.9 on a deployment: a plain WebSocket refused under `upstream_websocket: false`, a remote browser link with no zstd granted
`permessage-deflate` and every message deflated, opening its token's character alone, a bot link granted zstd sending
nothing deflated, the host's browser links capped apart from its bot link, `max_players_per_ip` holding a
second browser player but not a bot player, the end of the website session logging the character out, held by its fight
until it is over, and ending the link);
`WebSocketWireTest#a_plain_upgrade_is_refused_where_bot_links_alone_are_taken`;
`WebSocketWireTest#a_bot_link_is_granted_permessage_deflate_while_a_permit_is_free` (`permessage-deflate` alone, while a
permit is free, its context kept, what the client deflates read, the permit back when the link stops deflating or
ends); `BrowserDeflateBench` (§12.9, with `-Pfastrsc.botZstdCorpus`); `PageLinkTest` (the browser client's
side, `clients/java/browser`: the configs from WELCOME, a login's OPEN and its OPENED code, frames whole both ways, the
world's CLOSED, a lost link's reattach and its give-up, the probe, a rejected or renewed token, the page's leaving).

### 12.9 The browser client's link

The website's browser client (`clients/java/browser`) logs in over a bot link as the launcher does
(`docs/launcher-tunnel.md` §6, §13), D-browser-link:

- **The page's link.** The frame gets a browser token from `POST /api/play/token`, as before, and the client
  (`orsc.net.PageLink`, `orsc.net.BrowserLink`) opens one WebSocket to the world's address with the subprotocol
  `fastrsc-bot.1` once a socket needs it, its HELLO naming the client `fastrsc-browser` and carrying the token, offering
  no zstd. The token is never in a URL, a header or a login packet; the page clears its copy once the client has read
  it. The link's wire code is bot-link's `Wire`, compiled into the client from its source, and the frames before a
  login are answered with `:prelogin`'s (`CustomPreLogin`, `CustomLogin`, `ChannelFrames`), the launcher's own.
- **A socket of the client's** is answered before its login as the world answers a custom client: the configs request
  with WELCOME's configs and the close; a login opens a channel on the page's world, its uid and limits the login's, its
  password unread, and OPENED's code is the byte the client reads as its answer; the frames after it go whole as DATA,
  each at once; the world's CLOSED delivers what it sent, then the socket's end; the client's close of its socket is
  CLOSE. The configs request at the client's start and every login after share the link.
- **A lost link** (closed, or no PONG to a probe PING sent 5 s after the last, within 15 s) is opened again from 250 ms,
  doubling to 4 s, and each channel reattached, reattach only, its frames meanwhile kept up to 64 KiB, until four hold
  times have passed; a reattach refused other than 4 or THROTTLED ends the socket as a lost connection, and the client
  reconnects as it does. An open under way when the link goes is answered 8, as the launcher answers it. ERROR 2 or 11
  opens no link again on the token: a socket's connect then fails, or, once a WELCOME has given the configs, a login is
  answered 3.
- **A new token** after a logout (`OPENRSC.relogin`) signs the next link in; a link with no channel in use is let go at
  once, else once none is. Leaving the page closes each channel, then the link.
- **Compression.** A browser has no zstd, and offers `permessage-deflate` (RFC 7692) on every WebSocket, which the world
  grants a bot link's upgrade (`WebSocketWire`), never `deflate-frame`; the browser inflates it before the client sees a
  byte, so the client is unchanged. The world deflates each message, a tick's batch, at level 6, the context kept across
  messages both ways, its window 2^15 (`java.util.zip` has no other), the client's as it offers; a HELLO granted zstd
  then lets the compressor go and sends nothing deflated. Measured by `BrowserDeflateBench` (harness,
  `-Pfastrsc.botZstdCorpus=<dir>`) on §7.1's four recordings, each connection carried alone as a browser link carries
  its one channel, a tick's OUT bytes one message (DATA and BATCH), the frame's header counted; the dev box's i9-10900K,
  busy (a load of 30 to 40), so the CPU is an upper bound:

| Recording | Links | Raw a message | Level 6 | First 3 messages (the join) | CPU a message | Level 1 | Level 6, no context |
|---|---:|---:|---:|---:|---:|---:|---:|
| `AgilityTrainerSwarmIT`, walking laps | 7 | 298 B | 16.9% | 1,195 B, 50.2% | 7.1 µs | 21.0% | 51.5% |
| `RuniteCyclerIT`, a crowd of 40 | 41 | 254 B | 9.3% | 2,586 B, 36.1% | 5.1 µs | 10.7% | 37.5% |
| `VampireSlayerSwarmIT`, a quest | 11 | 44 B | 28.4% | 1,306 B, 46.6% | 2.5 µs | 30.2% | 98.0% |
| `WatchtowerV2SwarmIT`, a quest | 6 | 103 B | 17.7% | 1,119 B, 50.5% | 4.4 µs | 21.8% | 91.3% |

  - **The context** is the gain: a tick's message is small and mostly what the last ones said, so without it a quest's
    messages barely shrink (91 to 98% of raw) and a crowd's keep 38%; with it, 9 to 28%.
  - **Level 6** (Netty's, which upstream's WebSocket port grants) saves 10 to 20% more than level 1 for up to 1.7 times
    its CPU; at 5 µs a message, 1,000 links are 5 ms of the writers' CPU a tick, 0.8% of a core.
  - **Memory:** the compressor is about 240 KB off the heap (zlib's window, hash chains and pending buffer at memory
    level 8, which `java.util.zip` fixes), made at the link's first message; the decompressor about 60 KB once the
    browser's first compressed message is read. Both are ended when the link's reader ends, not left to the collector.
    About 300 KB a link, four times a player's heap (`docs/performance.md`, Memory per player), so the JVM's links
    holding a compressor are capped at `bot_transport_max_deflate_links` (1,000, about 300 MB): past it an upgrade
    grants none, and the link goes plain. A permit is taken at the upgrade and given
    back when the link stops deflating (zstd granted) or its reader ends.
- **The world** takes a browser token's HELLO with no zstd from any host (`SessionTokens.Kind.BROWSER`: a `browser` row
  of a website session; the operator's tokens of `AccountsCli tokens` are sign-ins'); counts a host's browser links
  apart from its bot links, at `bot_transport_max_browser_links_per_ip`, the WebSocket port's accept taking either kind
  up to both caps together and HELLO answering ERROR 6 past its kind's; holds a browser channel's player to
  `max_players_per_ip` and counts it there, not in `bot_transport_max_players_per_ip`; and records the browser's own
  upgrade (TLS, User-Agent, Origin) in the login history. Every other bot channel rule holds: no session id, no packet
  filter connection, no login read rate, the token alone its credential, a lost link's player held for the reattach.
  The end of the website session that minted the token (its logout, revoked by its user, log out everywhere) logs the
  character out at once, as every session its user ends elsewhere does (D-self-service-logout): an ordinary logout
  request, which logs it out if it may log out, then, two ticks on, its connection closed, as a client going away
  closes it, which waits out a fight or a duel as upstream does (RSCConnectionHandler.java:149,
  UnregisterRequest.java:50-69). Never a kick: no way out of a fight. A website logout ends only that session's
  browser tokens; the user's other website sessions keep theirs. A token revoked or lapsed otherwise ends the link at
  its next check (ERROR 11), within a minute, its players logged out the same way first, the logout and each CLOSED
  written before the ERROR; a token in use never lapses.
- **The token's lifetime** is the website's (`docs/2026-11-27-users-and-accounts.md`, Login tokens): unused for 2
  minutes, then 15 minutes idle after each login and logout, a token in use kept open once a minute. A logged-out
  page's link ends with ERROR 11 once its token lapses; the client's Log in asks the page for a new token, as after
  every logout.
