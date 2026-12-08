# bot-link

A Java client for fastrsc's bot transport: one connection to a server JVM (a *link*), signed in by a session token,
carries many characters of the worlds that JVM runs, each a *channel* whose bytes are its client family's game stream
after the login answer. MIT-licensed (see [LICENSE](LICENSE)); the rest of this repository is AGPL.

```java
LinkPool pool = new LinkPool(URI.create("wss://example.org/ws/kimchi-1"), sessionToken,
        BotLink.Options.defaults("mybot/1.0"), 4);
Channel ch = pool.open(new BotLink.OpenRequest(1002, 10010, "Alice", uid, limits));   // any world of that JVM
ch.code();            // the login code a socket's login answer would have been
ch.in(); ch.out();    // the game stream; flush() after each packet
ch.ended();           // completes with why it ended; LINK_LOST means the player is held for a reattach
```

- **Links:** `wss://`/`ws://` (WebSocket, subprotocol `fastrsc-bot.1`), `tls://` and `tcp://`. The plaintext ones,
  `ws://` and `tcp://`, go only to a loopback address unless `Options.plaintextAnywhere`, since the session token
  crosses in HELLO. A link speaks protocol 2: HELLO carries the session token once; WELCOME names the JVM's realm and worlds;
  OPEN names the world, the version (which picks the family) and the name, and carries no credential. A session the
  server rejects is `BotLink.LinkError` 11, a protocol it does not speak 2.
- **Sessions:** a link opens only the accounts of its session's user (`NOT_YOURS` otherwise). `TokenFile.load(path)`
  reads `name<TAB>token` lines from a file only its owner may read: the token that opens each account. The usual file
  is one line, `*<TAB><the runner's session token>`, which opens every account of its user on the same links; a line
  per account, or per user, names others, each token on links of its own.
- **Raw channels:** `open(request, receiver)` hands the server's bytes to a `Channel.Receiver` on the link's reader
  thread, as they come, and `Channel.send` sends bytes as they are: for a program that pipes a client's own frames
  through the link and reads no packet.
- **Writes** are held per channel and sent together, ended by a `BATCH`, when the server's next batch arrives or 5 ms
  after the first.
- **Opens** are held to the server's opens in flight; `THROTTLED` answers are waited out, or with
  `Options.waitOutThrottled(false)` thrown at once, as a program relaying a client's login wants. Any other refusal
  throws `BotLink.OpenRefused` with the status and the login code.
- **Closing:** `BotLink.close` (and `LinkPool.close`) sends what was written, then a `CLOSE` for each open channel, as
  each client's leaving would, and ends them `CLOSED`. A link lost (a failed read or write, an `ERROR`, silence) sends
  no `CLOSE`. A WebSocket link still ends with a Close each way when it can (RFC 6455 §7): this side's is 1000 when it
  closes the link or the server's `ERROR` ended it, 1008 when the server broke the protocol (the JDK client sends no
  1002); the server's Close is answered with its own status. A link lost to silence or a broken connection drops it
  without a Close, and the connection drops 2 s after a Close the server leaves unanswered.
- **Reattach:** a lost link ends its channels with `LINK_LOST`; the server holds their players for the hold time
  (`Welcome.holdS`), and an open of the same account by the same session reattaches, the full login state sent again.
  An `OpenRequest` flagged `reattachOnly` (OPEN's trailing `uv flags`, bit 0) does nothing else: when the world holds
  no such player it is refused (`REFUSED`, a code other than 4), never logged in afresh. `LinkPool.openManaged` reopens
  by itself, reattach only, for stream and raw channels alike, each try after a backoff, or a `THROTTLED` answer's
  `retry_after_ms` if longer, and up to as long again at random, for four hold times; it retries a `THROTTLED` only
  with `Options.waitOutThrottled(false)`, the open having waited it out otherwise. It stops at once when the reopen is
  refused or its connect is (nothing listening: the JVM gone), as a client's own socket ends with the JVM; a connect
  that times out is tried again. A channel ended `TAKEN_OVER` (another open of the account took it) is never reopened.
- **Compression:** the server's bytes after `WELCOME` come as one zstd stream when `HELLO` offers it, which a server
  requires of every link but one from loopback. `Options.compression` is `AUTO` (offered unless the server's host is a
  loopback address), `ON` or `OFF`. The decoder holds at most the 1 MiB window it offered, and a frame inside the stream
  is held to the frame limit as on a plain link. This side's bytes are never compressed.

## The wire

A client sends `F R B T 02`, then frames: a varint head, a varint length, the payload. An even head is DATA for
channel `head >> 1`; an odd head a control frame of type `head >> 1`: 0 HELLO, 1 WELCOME, 2 OPEN, 3 OPENED, 4 CLOSE,
5 CLOSED, 6 BATCH, 7 PING, 8 PONG, 9 ERROR, 10 ACK (the server's answer, at once, to a client `BATCH` whose optional
flags after its sequence number ask for one; bot-link's never do). `HELLO`'s capability bit 0, with a window log byte after it, offers
zstd; `WELCOME`'s grants it. `Wire.java` and `BotLink.java` have the field layouts; the server's design document has
the rest.
