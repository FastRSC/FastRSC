# bot-link

A Java client for fastrsc's bot transport: one connection to a world (a *link*) carries many characters, each a
*channel* whose bytes are the custom client's game stream after its login answer. Logins are by login token, not
password. MIT-licensed (see [LICENSE](LICENSE)); the rest of this repository is AGPL.

```java
LinkPool pool = new LinkPool(URI.create("wss://example.org/ws/1002"),
        BotLink.Options.defaults("mybot/1.0"), 4);
Channel ch = pool.open(new BotLink.OpenRequest(10010, "Alice", token, uid, limits));
ch.code();            // the login code a socket's login answer would have been
ch.in(); ch.out();    // the game stream; flush() after each packet
ch.ended();           // completes with why it ended; LINK_LOST means the player is held for a reattach
```

- **Links:** `ws://`/`wss://` (WebSocket, subprotocol `fastrsc-bot.1`), `tcp://` (loopback only on the server) and
  `tls://`.
- **Writes** are held per channel and sent together, ended by a `BATCH`, when the server's next batch arrives or 5 ms
  after the last flush.
- **Opens** are held to the server's opens in flight; `THROTTLED` answers are waited out. Any other refusal throws
  `BotLink.OpenRefused` with the status and the login code.
- **Reattach:** a lost link ends its channels with `LINK_LOST`; the server holds their players for the hold time
  (`Welcome.holdS`), and an open of the same account with its token reattaches, the full login state sent again.
  `LinkPool.openManaged` does that by itself. A channel ended `TAKEN_OVER` (another open of the account took it) is
  never reopened.
- **Compression:** the server's bytes after `WELCOME` come as one zstd stream when `HELLO` offers it, which a server
  requires of every link but one from loopback. `Options.compression` is `AUTO` (offered unless the server's host is a
  loopback address), `ON` or `OFF`. The decoder holds at most the 1 MiB window it offered, and a frame inside the stream
  is held to the frame limit as on a plain link. This side's bytes are never compressed.
- **Tokens:** `TokenFile.load(path)` reads `name<TAB>token` lines from a file only its owner may read.

## The wire

A client sends `F R B T 01`, then frames: a varint head, a varint length, the payload. An even head is DATA for
channel `head >> 1`; an odd head a control frame of type `head >> 1`: 0 HELLO, 1 WELCOME, 2 OPEN, 3 OPENED, 4 CLOSE,
5 CLOSED, 6 BATCH, 7 PING, 8 PONG, 9 ERROR. `HELLO`'s capability bit 0, with a window log byte after it, offers
zstd; `WELCOME`'s grants it. `Wire.java` has the field layouts; the server's design document has the rest.
