# fastrsc: item integrity across a rollback

An audit of every way items or wealth pass between players, of what a crash, a database crash, a reaped world and a
logout or hop leave behind at each point, and a proposal to close what is open. No main code is changed by it. Paths
are relative to the repo; `S/` is `server/src/main/java/fastrsc/server/`, `B/` is
`backbone/src/main/java/fastrsc/backbone/`, `P/` is `content/src/main/java/fastrsc/content/plugins/`, `A/` is
`content-api/src/main/java/fastrsc/content/api/`. Upstream claims cite `File.java:line` at `273e630b6`.

**Status.** §1 to §10 are the audit as it was made, on `main` at `7d255d1`. Since then the user has decided (§11);
F1 to F8 are fixed with tests and register rows (§12); the two sides of every hand-over the engine and the facade see
are saved together, and a world killed after each path the fixture drives stores the item once (§13); the audit log
and its hand-over rows are built (§14.6). §14 is the design these follow. What of it is not built is said where it
stands: the cap of §14.3, the stop's groups of §14.4, the kill at a random tick and the soak of §14.7. §15 is the
session lifecycle: a player leaves the world as its final row is taken, and nothing enters it before its join; built.

## 1. Summary

- **The user's concern is right, and it is shown on a real world** (§9): a player drops an item, another takes it and
  logs out, the world's JVM is killed with `kill -9` before the dropper's autosave, and the stored characters hold the
  item twice (`RollbackWindowTest`, on this branch). Nothing about it needs a trade.
- **The cause is one fact:** the durable state is one snapshot per character, each taken at its own time. A crash
  restores every character to its own last snapshot, and nothing makes those snapshots agree about an item that moved
  between two of them. A transfer from G to R at time t is duplicated when G's last save is before t and R's is at or
  after it; it is lost the other way round.
- **The forced saves on a trade and a duel do not make the cut consistent.** They are two saves in two transactions on
  two connections seven times in eight (§2, F1), a save already in flight swallows the forced one (F2), and the same
  two players can hand the item over on the ground, through a shop or by a kill, where nothing is forced at all. The
  receiver's logout, or its hop to another world, is a "save me now" button; the giver's side stays open for up to the
  autosave interval (300 s on the authentic conf, 240 s on the Kimchi realm's).
- **Several worlds make every window easier to use** (§5): only one world has to die, a link cut between one world and
  Postgres for the 30 s expiry is a crash that needs no server bug, and the saved side is already playing on a live
  world where the copy can be traded on before anyone looks.
- **Upstream has the same windows**, wider in places (§6). It never saves two players in one transaction either.
- **The proposal** (§8, §10): make the store's commits respect one rule, *a character is never committed holding an
  item unless the character it came from is committed without it, in the same transaction or an earlier one*. The
  engine records, at each transfer, that the receiver's next save depends on the giver's; nothing is written at the
  transfer. When a save is taken, the characters it depends on are taken with it and committed in one transaction. The
  hot paths (pickups, shops) pay one field write; the store pays an extra character in a transaction it was making
  anyway, a few a second at the measured rates. A dupe by rollback is then impossible, not just short-lived. Beside it:
  a per-save transfer ledger that an audit can sum (detection, for whatever the rule misses), and the auction house's
  rows moved into the character's transaction.
- **Found on the way**, each open today and independent of the proposal: F1 to F8 in §2.

## 2. How a character is saved today, and what was verified

| # | Claim given | Verified | Finding |
|---|---|---|---|
| 1 | A reaped world's sessions are freed, its saves refused, it halts unsaved | Read: the heartbeat reaps and fences (`B/WorldNode.java:98-133`, `:174`); every save's transaction checks the session row (`B/store/PgCharacterStore.java:1634-1647`, `check`); the tick stops at the fence and halts without a save (`S/GameServer.java:526-533`, `:1347`); a save refused with `SessionLost` lets the player go unsaved (`S/login/Logins.java:475-482`). Covered by `PartitionTest` and `EngineOnBackboneTest` (not rerun here) | Holds. It is what makes a reap equal to a crash; it does not make the crash consistent |
| 2 | A trade's and a duel's completion force a durable save of both, in one transaction | Both are asked (`S/player/Trades.java:428-429`, `S/player/Duels.java:531-532`), taken by the same between-ticks pass (`S/login/Logins.java:349-375`) and handed to the store together. The store then splits them by lane (`PgCharacterStore.java:1549-1562`), the lane being the username hash modulo the lane count (`:173-175`), 8 by default (`B/DeploymentConfig.java:145`) | **F1.** One transaction only when both names fall on one lane: 1 in 8. Otherwise two transactions on two connections, committed independently |
| 2b | "What if one logs out in the same tick" (hardening §3) | The pass now gives the release to the last of a player's saves in it (`Logins.java:352-371`), so neither is refused | Fixed on main. Both partners are still in one pass, and still split by lane |
| 3 | Autosaves commit lazily, final and forced saves wait for the flush | `PgCharacterStore.java:1636-1642`: `synchronous_commit` off only when every write of the transaction is periodic. Postgres replays its log in order, and a commit that waits flushes the log up to itself, so what survives is a prefix of the commits | Holds for the database. **F4** is what the world does afterwards |
| 4 | The user's concern | §9 | Demonstrated |

**The findings.** F1 to F4 are in the store and its callers; F5 to F8 are in the auction house, the staff tools and the
shutdown.

- **F1. A trade's two saves are two transactions.** A crash between the two commits (a few ms apart at the median,
  up to the p99 of a commit, 0.3 to 0.6 s on the bench box) leaves one offer duplicated and the other destroyed. Even
  on one lane the transaction is not all-or-nothing: a character whose session is lost is left out and the rest
  committed (`PgCharacterStore.java:1644-1650`, `:1681-1684`), and after any failure that is not an outage each character is written
  alone (`:1659-1665`), so a character whose row cannot be written fails alone while its partner commits.
- **F2. A forced save is swallowed by one in flight.** `GameServer.autosave` returns when `p.saving` is set
  (`S/GameServer.java:835-842`); `saving` is set from the queueing to the commit's completion (`Logins.java:502`). The row
  of the save in flight was built at its pass (`Logins.java:370`), before the trade. `durableSave` then only makes the
  *next* save durable, and the next save is the next autosave. So a trade completed while one partner's autosave is
  still committing leaves that partner unsaved for up to the autosave interval, the other saved at once. A player knows
  its own autosave times (login plus a multiple of the interval, `S/player/PlayerEvents.java:311-315`, `Logins.java:1763`);
  the commit has to outlast a tick, which is the p99 on the bench box and the rule during a database stall.
- **F3. A save that fails for another reason than an outage is dropped** (`Logins.java:491-494`): logged, `saving`
  cleared, nothing queued again. A character whose row cannot be written (a constraint, a bug) stays at its old save
  while it plays and hands items on, with no crash needed: the one-sided state arrives when it leaves. No such row is
  known; the path has no guard.
- **F4. After a Postgres crash the store's dirty image is ahead of the database.** A lazy autosave's commit returns
  before its flush, and the store then takes the written row as the character's stored image
  (`PgCharacterStore.java:1689`). If Postgres crashes within the flush delay, the commit is gone, the worlds ride the
  outage out (`docs/backbone.md`, Outages) and keep the image. Every later save writes only what differs from the image,
  so what the lost commit wrote is never written again: an inventory slot the player emptied by dropping an item stays
  filled in the database for as long as the slot stays empty in memory, and the item is back at the next login while
  whoever took it has it too. A slot filled in the lost commit and changed later may also fail its write. Read from the
  code, not run; the test is in §9. This one needs no world crash.
- **F5. The auction house's rows and the character's save are separate transactions, and a failed row write is
  dropped.** `AuctionTables.put` and `putClaim` discard the store's future (`S/market/AuctionTables.java:145-167`); the
  store tries a transaction three times at once and then throws (`B/Database.java:144`, `PgCharacterStore.java:1918-1946`).
  The character's save, by contrast, waits out an outage and is written later (`Logins.java:483-490`). So during an
  outage of a few seconds a cancel returns the item to its owner, the owner's save is written afterwards, and the
  cancelled row never is: at the world's next boot the listing is live again and the owner has the item (a dupe, at any
  later restart, clean or not). A purchase leaves the listing unsold and the buyer with the item; a collection leaves
  the claim unclaimed and the bank filled. A new listing goes the other way (item lost).
- **F6. A collection from the auctioneer is not saved** (`S/market/Market.java:340-359`): the claim rows are marked
  claimed at once, the bank waits for the autosave. A crash in between loses the items (upstream's behaviour,
  PlayerCollectItemsTask.java:39-53). Loss, not a dupe.
- **F7. A staff removal from a player who is "offline" writes the database without the session**
  (`PgCharacterStore.java:940-965`, from `A/database/WorldDatabase.java:535-576`). On a deployment the player may be
  online on another world, whose store holds a dirty image of the same rows; the removal then holds or not depending on
  which slots that world writes next. Staff only; an integrity fault, not a player's dupe.
- **F8. A stop that cannot finish its saves is a partial save.** The shutdown saves everyone (`S/GameServer.java:1455`);
  a save that fails is logged and the rest are committed, lane by lane. A stop during a database flap, or one that runs
  into its 60 s limit, leaves some characters at the stop and some at their last autosave: the same inconsistent cut as
  a crash.

Seen on the way: an auction that expires returns the amount first listed, not the amount left (upstream
Market.java:82-83), which no listing reaches while the time limit is at its maximum, now fixed (U168); and left as
upstream has it, a gnome ball in flight is given to the catcher without checking that the thrower still held it (`P/authentic/minigames/gnomeball/GnomeBall.java:66-74`).

## 3. The rule of a dupe

Let `s(c)` be the time of character c's last committed save when a world dies. An item that left G at `t1` and
entered R at `t2 >= t1` (the same instant for a trade, apart for the ground and a shop) comes back:

| `s(G)` | `s(R)` | After recovery |
|---|---|---|
| before `t1` | before `t2` | G has it. Consistent: the transfer never happened |
| at or after `t1` | at or after `t2` | R has it. Consistent |
| at or after `t1` | before `t2` | Nobody has it. A loss, as anything unsaved is lost; what stood on the ground or in a shop's stock is lost the same way |
| **before `t1`** | **at or after `t2`** | **Both have it. A dupe** |

What decides `s(c)`:

| Save | When | Commit |
|---|---|---|
| Autosave | every `auto_save` from the login, per player (`PlayerEvents.java:311-315`): 300 s (`deploy/radium.conf:29`), 240 s (`deploy/kimchi.conf:29`) | lazy: up to about 600 ms of them lost in a Postgres or box crash |
| Forced | a trade's and a duel's end, a bank preset loaded (`S/player/BankPackets.java:437`), the auction house's tasks, `::saveall` (`P/authentic/commands/Admins.java:453-460`) | waits for the flush |
| Final | a logout, a hop (a logout and a login), the idle time-out, a kick, a clean stop | waits for the flush, with the session's release |

So for an attacker the receiver's side is free: R logs out or hops and `s(R)` is now. The giver's side is the window:
from the transfer to G's next save, during which the world has to die. Any path where G is not saved at the transfer
has a window of up to `auto_save`.

## 4. The transfer paths

"Window" is how long after the transfer a world's death leaves the dupe row of §3, given that the receiver saves at
will. "Interval" is up to `auto_save` less whatever delay the path imposes.

| # | Path | Where | Changes | Saved when | One transaction | Verdict |
|---|---|---|---|---|---|---|
| 1 | Trade | `S/player/Trades.java:380-432` | both inventories | both forced, same pass (`:428-429`) | 1 in 8 (F1) | **One-sided window:** the gap between two commits (ms; p99 0.3 to 0.6 s), or the interval when a save was in flight (F2) |
| 2 | Duel stake | `S/player/Duels.java:511-533`, from `S/player/Death.java:59` | loser's inventory to the ground as the winner's; winner on its pickup | both forced at the death, the winner before it holds anything; the winner's pickup at its own next save | no | Safe against a dupe while the loser's forced save commits (giver first). Open through F1 to F3 only. A crash before the winner's save loses the stake |
| 3 | Drop, another's pickup | drop `S/player/ItemActions.java:40-112`, `S/player/Items.java:215`, `:248`; take `S/player/Interactions.java:587-617`, `S/player/Items.java:173-190` | dropper, then taker | neither | no | **One-sided window: interval less 64 s** (a drop is its owner's for 64 s, `S/model/GroundItem.java:6-7`, `S/view/ViewUpdater.java:1342`). 236 s on the authentic conf; none on Cabbage's 60 s, where the dropper's autosave always comes first |
| 4 | Drop in a loot-sharing party | `S/model/GroundItem.java:57-66` | as 3 | neither | no | **One-sided window: the whole interval** (a party member sees the drop at once) |
| 5 | Telegrab | `S/player/Magic.java:1035-1114` | as 3 or 4 | neither | no | As 3 or 4 |
| 6 | Death to a player | `S/player/Death.java:246-271` | victim's items to the ground as the killer's, seen at once | neither | no | **One-sided window: the whole interval.** Two accounts suffice: one kills the other, loots, leaves |
| 7 | Death to an NPC or nothing | `Death.java:262-265` | victim's items to the ground as nobody's, seen at once | neither | no | **One-sided window: the whole interval** |
| 8 | NPC drop, world spawn, holiday and staff drops | `S/npc/NpcDeath.java:335`, `:465`; `S/model/GameWorld.java:339-345`; `A/event/custom/HolidayDropEvent.java:66` | taker only | taker's next save | n/a | **Safe:** a source, not a transfer. A crash loses the taker's unsaved gain |
| 9 | Shop: one sells, another buys | sell `S/player/Shops.java:243-316`, buy `:152-216`; stock in memory (`S/model/Shop.java:107-141`) | seller's item to the stock, buyer's coins for it | neither | no | **One-sided window: the whole interval.** The seller rolls back to the item; the buyer keeps it for the shop's price |
| 10 | Bank | `S/player/BankPackets.java` | one character | autosave; a preset's load forced (`:437`) | n/a | **Safe:** no second character. Presets are the character's own |
| 11 | Auction: list | `S/market/Market.java` (`newAuction`) | seller's inventory; a listing row | one transaction of both, with the players the seller's saves go with (an item handed over in the tick before), the items held aside until it answers (`docs/auction-house.md` §2) | yes | **Safe** (D-auction-operations) |
| 12 | Auction: buy | `Market.java` (`buy`) | buyer's coins and item; listing row; a claim row for the seller's coins | one transaction of all, the listing locked; live, the coins held aside until it answers | yes | **Safe**, across the realm's worlds too: two buying the last make one sale (D-auction-operations, D-auction-shared) |
| 13 | Auction: cancel, collect, expire, moderator delete | `Market.java` (`cancel`, `collect`, `checkAndRemoveExpiredItems`, `moderatorDelete`) | rows; owner's inventory or bank | one transaction of the rows and the owner (none for an expiry or a delete, whose claim is the seller's) | yes | **Safe** (D-auction-operations) |
| 14 | Use on a player: gnome ball, Shield of Arrav and Hero's Quest hand-overs | `P/authentic/minigames/gnomeball/GnomeBall.java:54-83`, `P/authentic/itemactions/ArravInvUseOnPlayer.java:37-56`, entry `S/player/Interactions.java:179-222` | giver and receiver | neither | no | **One-sided window: the whole interval** (low value: quest items, a ball) |
| 15 | Crackers and presents | `P/authentic/misc/ChristmasCracker.java:56-102`, `P/authentic/misc/HalloweenCracker.java:124-171`, `P/custom/misc/Present.java:369-404` | user loses the cracker; a prize is made for one or both | neither | no | **One-sided window: the whole interval**, as a mint: the user rolls back to the cracker, the other keeps the prize (a party hat) |
| 16 | Party chests | `P/authentic/itemactions/SeersPartyChest.java:33-82`, `EventPartyChest.java:42-80` | depositor's stack to the ground as nobody's after 1 to 5 s | neither | no | **One-sided window: the whole interval.** Any tradable stack |
| 17 | Hopper, Legends bowls, ashes | `P/authentic/misc/Hopper.java:22-62` and others | one player's item becomes a public one | neither | no | One-sided window, trivial value |
| 18 | Staff: `::item`, `::bankitem`, `::setbank`, `::swapitem`, wipes | `P/authentic/commands/Admins.java:991-2018` | target | not saved online; offline removals written at once, unsessioned (F7) | n/a | Sources and sinks, staff only. A crash undoes an unsaved grant or wipe |
| 19 | Party, clan, global chat | `S/player/Parties.java`, `S/player/Clans.java` | no items; a party changes who may take a drop (row 4) | n/a | n/a | **Safe:** nothing moves |
| 20 | Import | `docs/backbone.md`, The importer | a new character and its auction rows, in the import's transaction; once ever per source account | at once | yes | **Safe** |
| 21 | Login of one account twice | design §2, U1 | | | | **Safe:** refused at validation and at the claim |

No player-on-player thieving, gambling content, clan bank or trade-like minigame exists in the port (searched; the
plugin sweep is the table's rows 14 to 18).

**What each failure leaves, for every row marked one-sided:**

| Failure | Effect |
|---|---|
| The JVM dies (`kill -9`, an out-of-memory kill, the box) | Each character at its own last commit: the dupe row of §3 for every transfer inside its window |
| Postgres crashes, the worlds live | The database loses at most the last 600 ms of lazy autosaves, as a suffix. The worlds go on from memory, so nothing rolls back; the fault is F4, which needs no world crash |
| Postgres and the JVM die together (the box) | As the JVM's death, the giver's side up to 600 ms wider |
| The world is cut from Postgres, then reaped | A crash dated at its last commit before the cut. It plays on for the expiry and more, all of it rolled back; what happens during the cut is consistent (nobody commits), what happened before it is the JVM's case. Its saves waiting for the database are refused once it is reaped |
| The receiver logs out or hops | Its final save commits now: the receiver's side of the dupe row, at will |
| The giver logs out | Its final save commits: the window closes |
| A clean stop | Everyone is saved; consistent unless some saves fail (F8) |

## 5. Several worlds

Upstream is one world; a crash takes the whole game down, and what the operator restarts is everything at once. With
several worlds on one Postgres each window above is easier to reach and to profit from:

| | One world | Several |
|---|---|---|
| What must fail | the whole game | any one world: more JVMs, more hosts and more links, each of which can fail alone |
| A failure without a server bug | none that leaves anyone saved | a world cut from Postgres for the expiry (30 s, `deploy/radium.properties:17`) is reaped and rolls back whole. Flooding one host's link is a crash trigger |
| The receiver's save | a logout | a hop: the final save, and the receiver is on a live world a few seconds later |
| After the failure | nobody is online until the restart; an operator could look first | the other worlds never stopped. The saved copy is traded, sold to a shop or listed in the realm's auction house within the minute, and is spread over other characters before the dead world is back |
| Picking the moment | the attacker's own crash | also any world's unplanned death: a player who notices one (its players vanish from friends lists) only had to be holding a fresh hand-over, which a script can keep doing all day at no cost when nothing fails |
| Repair | roll the one database back to a backup | no cut of the database is right for the live worlds, which have played on |

Per path, the window's length does not change (it is the giver's world that must die, and the item passes within one
world: the ground, shops and trades are a world's own), but rows 1 to 7, 9 and 14 to 16 all become usable by anyone
who can make or await one world's death, with the receiver safely elsewhere.

The cross-world features:

- **The auction house** is the realm's, served by every world of it (`docs/auction-house.md`). A purchase is a transfer
  between characters who may be on different worlds, which no pair of saves can order, so each operation is one
  database transaction of its rows and its character, decided on the rows as locked; what the player pays is held
  aside until it answers. A world that dies leaves each operation's before or after.
- **Sessions.** One identity is never on two worlds (the claim, `docs/backbone.md`, Sessions). A hop waits for the old
  world's final save; a reaped world's player logs in elsewhere as last committed and the dead world can write nothing
  more. A claim of a session whose holder is up but stale reaps the holder first, so none of its saves, a group's
  included, lands after the claim. No window was found in the session's own movement.
- **Clans and global chat** carry no items. **Parties** stay within a world.
- **Staff tools** on another world than the player's: F7.

## 6. Against upstream

| Path | Upstream at `273e630b6` | fastrsc |
|---|---|---|
| Saves | one transaction per player, never two players in one (PlayerService.java:82-108); the row read live on the login thread (PlayerSaveRequest.java:40-58), so torn within a player | one row built on the game thread (U20); several characters in a transaction only by lane |
| Trade | both saves asked (PlayerTradeHandler.java:463-464), written one after the other by the one login thread in a 50 ms pass (LoginExecutor.java:78-84) | the same window, a little narrower (two lanes commit at once, not in turn). F2 is upstream's too (Player.java:2702-2716), narrower there since its save reads the live player when it runs |
| Duel | both asked at the death (Duel.java:200-201) | the same |
| Ground, deaths, telegrab, shops, use on a player, chests | no save (GroundItemTake.java:59-101, Inventory.java:494-535, SpellHandler.java:1176-1328, InterfaceShopHandler.java:122-326) | the same windows, the same lengths (`auto_save` is the conf's) |
| Failed save | after three failures the logout completes unsaved (PlayerService.java:86, :115) | a save that meets an outage waits and is written (narrower); another failure is dropped (F3, the same) |
| Auction house | rows are single statements at once on a thread of their own, the save a later transaction (GameDatabase.java:640-743, NewMarketItemTask.java:109-130, BuyMarketItemTask.java:65-105); the shutdown runs the market after the save executor has stopped (Server.java:608, :621) | the same order of rows and saves; no race with the game thread (U10). F5 is wider than upstream's while a database is out: upstream's statement fails with the save |
| Lazy autosaves | every commit waits | F4 is fastrsc's own |
| A second login | both answered, the second's events run: a dupe (U1) | refused |
| Crash triggers | a tick's `Error`, a full log queue (U23), unbounded buffers (hardening B2 to B5) | fixed or bounded (`docs/hardening.md`) |
| Worlds | one | several: §5. This is where fastrsc is wider than upstream |
| Unique item ids | `itemstatuses.itemID` is the key of a stored stack row, given at a save (MySqlGameDatabase.java:2079-2102); a bank stack of an unstackable item is one id, and a withdrawal makes new ones | none: `character_items` is keyed by character, container and slot. Upstream's id identifies a row, not an item, and says nothing about a duplicate |

## 7. How often each path runs

No count of a live human population exists. The two sources are the load generator's own action counts at 2,000
players (`perf/` runs `i5-r1-crowded-perf-*`, `updcap-r1-*`, `i5-r2-*`) and the inbound packets of the bot corpus
`7ef722825-8c2855b8b-full` (every third file, 1,063,557 player-ticks, counted from the files without a replay). Both are
client requests, not confirmed events: the server counts neither pickups nor drops (`S/ops/WorldMetrics.java`).

| Event | Per tick at 2,000 players | Per second | Confidence |
|---|---|---|---|
| Take requests | 5 to 28 | 7.5 to 43 | measured, retries included: an upper bound on pickups |
| Pickups that succeed | 1 to 3 | 1.5 to 5 | derived (the generator's fighters bury 0.5 to 0.7 bones a tick, plus coins) |
| ... of an NPC's drop by its owner | most | | a guess; the generator's are all of this kind |
| ... of another player's drop | 0.05 to 1.5 | 0.08 to 2.3 | a guess: 5% to 50% of pickups. The corpus shows 0.03% of takes following another connection's drop, in test scenarios |
| Drop requests | 4 (corpus) to 100 (generator) | 7 to 155 | measured; the generator's figure is an artefact (below) |
| Shop buys / sells | 0.5 / near 0 | 0.7 | corpus only, low |
| Trades completed | 0.4 to 0.6 | 40 to 56 a minute | measured |
| Duels, auction operations | not measured | | no source has them |
| Player deaths | 0.02 to 0.05 | 1.5 to 5 a minute | measured |
| Bank deposits / withdrawals | 1.2 to 2.1 / 4 | 2 to 3.3 / 6.3 | measured |
| Autosaves | | 6.7 (300 s), 33 (60 s) | derived |
| All saves at 300 s | | 8.6 to 9.5 | measured (`docs/persistence-bench.md`) |

What a save costs (`docs/persistence-bench.md`; the dev box, Postgres 18, 8 lanes):

| | |
|---|---|
| One small durable save alone | 2 to 3 statements, 0.4 to 0.5 kB of log, 4 to 6 ms, nearly all the flush |
| A durable transaction at 9.5 saves/s | p50 14 ms, p99 538 ms, 1.3 saves each |
| A durable transaction at 631 saves/s | p50 28 ms, 48 saves each, 0.25 kB of log a save |
| A lazy autosave's transaction | p50 3.6 to 4.5 ms, p99 65 to 77 ms |
| Sustained | at least 1,564 saves/s |

**A forced joint save at each pickup of another player's drop** (the user's first thought) would add, at the guesses
above, 0.16 to 4.7 character saves a second in the likely range and 86 a second if every take request were one: between
noise and the 60 s autosave's load, 5% of the ceiling at worst. So even the eager form is affordable in throughput. Its
costs are elsewhere: it is durable only a commit later (a p99 of half a second is a tick), so it narrows the window to
a tick without closing it unless both characters go in one transaction; and every plugin path of §4 has to be found and
given the call. The proposal in §8 keeps the joint transaction and drops the per-transfer write.

To firm the split up: counters in `GameWorld.dropItem` and `Items.groundItemTake` by origin (NPC drop, a player's
inventory, spawn) and by taker (owner; another while private; another once public), through `WorldMetrics`, and one
bench window. The generator's drops are probably refused: on a world without drop-X it sends a two-byte drop
(`load/src/main/java/fastrsc/load/Wire.java:182-188`) where the parser wants four (`S/protocol/custom/Parser.java:88`),
which this audit's test met with its first drop; that would be the untraced 10,500 drop requests a minute of
`docs/performance.md`.

## 8. Options

### A. Fix the forced saves as they stand (F1, F2, F3)

A pass's saves that belong together (a trade's two, a duel's two) go to the store as a group, and a group commits in one
transaction on one lane or not at all: no leaving one out for a lost session, no writing one at a time after a failure.
A forced save asked while one is in flight queues another when that one completes. A failed save is asked again, and a
character that cannot be saved is reported and kept from giving items away.

- Closes: row 1, and row 2's dependence on F1 to F3. Nothing else.
- Cost: none measurable; the two saves were being written anyway.
- Seen by a player: nothing.
- Fails when: nothing new. A group across lanes has to wait for whatever either lane already holds of its members (a
  barrier on each member's own lane, then the group on one), which is the only new ordering.
- Test: the harness of §9 with the kill placed between the two commits (a store hook that parks the second lane), and
  a trade completed while a slow commit is in flight.

### B. A joint forced save whenever an item crosses between players

The ground item carries the character it left (it has `owner` already, `S/model/GroundItem.java:14`, but an NPC's drop
has an owner too, so a new field: whose inventory it came from); a pickup by another forces a save of both in one
transaction (A's grouping). The same at a shop's stock, a death, each plugin hand-over.

- Closes: rows 3 to 7, 9, 14 to 16, if every site is found.
- Cost: §7: 0.2 to 5 saves a second likely, 86 at worst; durable, so each pays a flush (shared within a lane).
- Seen by a player: nothing.
- Fails when: a site is missed (the plugins hold 57 ground-item sites and every `UsePlayer`); the giver has logged out
  (already saved: fine); a chain (G to H to R within one interval) needs H's save to carry G's, which is C's rule.
- Test: §9's harness per path.

### C. Saves ordered by what they depend on (recommended)

The rule: **a character is never committed holding an item unless the character it came from is committed without it,
in the same transaction or an earlier one.** That is exactly the absence of §3's dupe row, for any crash at any moment.
It does not need a save at the transfer; it needs the receiver's *next* save, whenever it comes, to bring the giver's
with it.

- **Marking, on the game thread, no I/O.** Each player has a counter of saves taken (the pass's snapshot) and a small
  set of dependencies `(giver, the giver's tick of giving)`.
  - An item that leaves a character for the world carries `(from, tick)`: on the ground item, and on a shop's stock as
    a short list per item id of what players sold above the base stock.
  - An item that enters a character adds that pair to its dependencies, unless the giver's last committed snapshot is
    already at or after the tick, or the giver is the receiver.
  - A direct hand-over (trade, duel stake, a plugin's use on a player) makes each depend on the other.
  - The default is conservative and needs no list of sites: in the facade, any change to a player's inventory or bank
    made while another player's action runs makes the two depend on each other, and any ground item made during a
    player's action carries that player. Over-marking costs an extra character in a later transaction, never
    correctness. NPC drops and spawns can be left unmarked as an optimisation (their `npcDrop` and `loc`).
- **Saving.** When the pass takes a player's save (autosave, forced, final), it takes with it every character the
  player depends on that is still online and not yet committed past the tick, and theirs in turn, and hands the set to
  the store as one group (A's grouping). A giver that has left the world was committed by its final save, which is
  earlier: the dependency is already met. A lazy autosave's group may stay lazy: the database keeps a prefix of
  commits, so a lost lazy commit takes with it everything committed after it.
- **Closes:** rows 1 to 7, 9 and 14 to 17, on a JVM's death, a reap, a box's death and a partial stop (F8), with any
  number of worlds: what is durable is a consistent cut at every instant, so there is no moment for a kill to aim at.
  With E it closes rows 11 to 13.
- **Does not close:** F4 (the image, fixed apart, below), sources that mint (row 15's prize is closed only because the
  cracker's user and the receiver depend on each other; a mint with no second character is not a transfer), and logic
  dupes that need no rollback.
- **Cost per tick:** a field write per ground item made and per item taken; a list entry per shop sale above base
  stock. In the store: one more character in a transaction, per dependency not already met when the receiver saves.
  Most are met for free (a drop is private for 64 s and its dropper autosaves every 60 to 300 s), the rest are bounded
  by the pickups of other players' drops, 0.1 to 2.3 a second at §7's guesses, each a row of 0.25 to 0.7 kB in a
  transaction already being made. No extra flush for autosaves. A crowd that hands items round in a circle makes one
  transaction of the circle; the store commits 256 characters in one already.
- **Seen by a player:** nothing. A logout's final save may carry a few more characters, and a hop waits for it as it
  does now.
- **Fails when:**
  - a giver cannot be saved (F3's case): its receivers cannot be either. The choice (§10) is between holding the
    receivers' saves until an operator acts, and letting them through with the transfer written to the ledger (D) as a
    known possible duplicate;
  - the database is out: the group waits as a single save does;
  - an item reaches a character by a path the facade's default does not see. D's audit is the net for that.
- **Test:** §9's harness with the kill at a random tick, thousands of rounds of scripted hand-overs on every path, and
  an audit of the store after each: per item id, the total never above what was seeded plus what the world minted.

**With it, F4's fix:** after a lane's connection is lost, every character that committed lazily on it within the
flush delay is written whole at its next save (its image dropped), not as a difference.

### D. A transfer ledger, summed by an audit

Each save's transaction also writes, for items that crossed between characters since the character's last save, a row
per `(character, item id, other character)`: amount in from players, amount out to players. No row for what came from
or went to the world. The realm's invariant: per item id, the sum of "in from players" never exceeds the sum of "out
to players" (the difference is what stood on the ground or in a shop when a world died). An audit sums the rows since
the last one; an excess names the item, the amount and the pairs.

- Closes: nothing by itself. It detects a rollback dupe of anything, stackable or not, and attributes it, so an
  operator can take the copy back from where it went. It is also C's proof in production and the oracle of C's tests.
- Cost: rows only for cross-player movement, in transactions already made: at §7's rates 0.1 to 5 rows a second a
  world, 0.5 to 25 a second at 10,000 players, 3 to 130 MB a day at 60 bytes a row before pruning; summed rows can be
  folded into a per-item total daily. The game log already writes a text line for every pickup, telegrab and shop sale
  (`S/player/Items.java:187`, `S/player/Shops.java:211`, `:314`), which is more.
- A per-world journal written at each transfer, replayed or reconciled at recovery, is the eager form of this. It
  costs a row per transfer on the write path, is durable only after its batch (the game log's is 50 ms), cannot undo a
  copy that has already been traded on from a live world, and with C in place has nothing left to reconcile. Not
  recommended beside C.
- Seen by a player: nothing.
- Test: C's harness with C switched off: every round that kills inside a window must show an excess.

### E. The auction house in the character's transaction (F5, F6, rows 11 to 13)

The store takes a save together with the auction rows the same task changed, and commits them as one group: a listing
with its seller's save, a purchase with the buyer's save, the listing's row and the seller's claim, a cancel or a
collection with the owner's save. The in-memory tables change as now. A group that meets an outage waits whole.

- Closes: rows 11 to 13 and F5, F6; and it is the shape a cross-world auction house needs (§5).
- Cost: the auction's writes are already forced saves; they become one transaction instead of two or three.
- Seen by a player: nothing.
- Test: §9's harness on each task; a Postgres stopped across a cancel, then a restart of the world.

### F. Unique ids, lots, and conservation

Asked by the user: every item carries a unique id, so a duplicate cannot exist, or is at least found.

- **What an id can and cannot do.** After a rollback dupe the giver's restored row and the receiver's saved row carry
  the same id. An id therefore *detects* the dupe exactly. It *prevents* it only if the store refuses to commit a
  second holder of an id, and then the receiver's save fails until the giver's is committed: the constraint is C's
  rule enforced by the database, and something still has to bring the giver's save along, which is C. So ids are a
  second line behind C, not a replacement.
- **Unstackable items.** In the inventory and on the ground an id per item is cheap: 8 bytes a row, drawn from a block
  the world takes from a sequence. The bank is the difficulty: it stacks unstackable items, and the bulk goods of this
  game are unstackable in the inventory (ores, bars, logs, fish, bones). A bank row of two million bones would be
  16 MB of ids. Upstream's `itemstatuses` gives one id to the row and new ids at a withdrawal (§6), which identifies
  nothing. Keeping ids through the bank is only practical for a short list of items worth tracking one by one (rares,
  the top of each gear line), as an id array on the bank row.
- **Stacks as lots.** A stack held as amounts under lot ids: a split makes a child lot, and a merge either keeps
  both lots (the row grows with every trade the coins have been through) or folds them into one (the identity is
  gone). Money that circulates must fold, so lots end as plain amounts. A fungible amount has no identity to
  duplicate; only its total can be wrong.
- **Conservation.** The total of an item in a realm changes only at sources (NPC drops taken, skilling, shops' base
  stock, quest rewards, staff grants) and sinks (alchemy, eating, burying, lost ammunition, sales never bought back,
  items that despawn, deaths). A full double-entry ledger of every movement would write at the hot paths (every
  pickup, every fish caught) and still could not tell a duplicated ore from a mined one. The transfer ledger of D is the
  part of it that is cheap and decisive: transfers between characters must balance exactly, with no source or sink to
  hide in, and the rollback dupe is a transfer. Sources and sinks are then counted in memory per item id at the two
  funnels every change goes through (`Items.inventoryAdd` and the removals) and published as metrics, where a mint rate
  out of line shows as an anomaly, not as a proof.
- **Cost at 10,000 players.** Ids on carried and worn unstackables: at most 41 rows a character, 3 MB in all, and no
  extra writes (the id is a column of a row written anyway). Ids through the bank for a tracked list: a few ids on a
  few rows. Conservation counters: memory only. The ledger: D's figures.
- **Prevent or detect:** detect, and let an operator reverse; prevention is C's.
- **The hybrid that makes sense:** C to prevent; D for every item, to detect and attribute; ids only on a tracked list
  of valuable unstackables, kept through the bank, for lineage ("where did this party hat come from") and as a
  unique index that turns a missed dependency into a refused save and an alert. Decide the list later; C and D do not
  depend on it.

### G. Tag saves with the world's tick and roll a dead world back to one cut

At recovery, every character of the dead world is rolled back to the oldest last save among them. It needs each
character's earlier saves kept (the cut is up to an interval back), and it cannot include a character that hopped away
and has played on a live world since, which is exactly the receiver of §5. Rejected: it repairs the single-world case
at the price of a history, and not the case that matters.

### H. Hold a dead world's players until it is reconciled

A reaped world's sessions stay held until a reconcile job (D's audit over the ledger, or an operator) has run; nobody
who was on it logs in elsewhere before. It stops nothing: the receiver left before the crash. It only keeps the
*giver's* restored copy off the live worlds for a while. With C there is nothing to reconcile. Not recommended.

### I. Persist shop stock, or force the seller's save

Subsumed by C (the stock's short list). Persisting stock would change what a restart shows a player (a restocked shop
now), which the contract forbids.

### J. Rate limits and crash hardening

`docs/hardening.md` removed the known crash triggers. Worth keeping up, and worth an alert on any world's unclean
death, but a reap needs no bug (§5), so it is not a fix.

## 9. Tests

**Run here: `RollbackWindowTest`** (`backbone/src/test/java/fastrsc/backbone/engine/RollbackWindowTest.java`, this
branch; needs `-Pfastrsc.dataRoot`). A Uranium world in a JVM of its own on the test's Postgres, two accounts over real
sockets. One is given a bronze pickaxe in its stored inventory, logs in and drops it; after 70 s the other takes it and
logs out; the test waits for that final save's row; then the world's process is killed (`destroyForcibly`, SIGKILL),
well inside the dropper's 300 s autosave. The store then holds the pickaxe in both inventories. It passes (one run, 85 s): the
dupe is real on the real store. The test asserts the dupe, so it fails once the window is closed, and is then turned
round. Its first run failed to drop at all: a drop on a world without drop-X needs four bytes (§7).

**The harness the options need** (not built):

- The same shape as a parameterised suite: a scripted hand-over per path of §4 (trade, stake, drop, party drop, kill,
  shop, cracker, chest, each auction task), the receiver's save by logout and by a hop to a second world, and the kill
  at each point: before the first save, between two commits (a store hook that parks one lane's commit), after the
  receiver's save, and at a random tick. After each: the world booted again, and per item id the stored total compared
  with what was seeded plus what the world minted.
- A reap in place of the kill: the world behind `TcpProxy`, cut for the expiry (`PartitionTest`'s way).
- F4: a world on `RestartablePostgres` with `wal_writer_delay` raised; a drop, the autosave, then the postmaster
  killed (not stopped) inside the delay and started again; the player plays on and logs out; the stored inventory is
  compared with the one it logged out with. Built for the case that duplicated, a drop another takes after the
  crash (`LazyAutosaveCrashTest`, §13), and as the kill harness's crash (§14.7).
- F5: Postgres stopped across an auction cancel, started, the world stopped cleanly and booted: the listing and the
  inventory counted.
- The soak: the load generator with a hand-over activity on every path and a world killed every few minutes, the
  ledger's audit after each. Built: `SoakTest`, §14.7.

## 10. Recommendation

| Rank | Build | Closes | Size |
|---|---|---|---|
| 1 | **A**: grouped commits across lanes that are all-or-nothing; a forced save asked during one in flight is taken after it; a failed save asked again | F1, F2, F3; row 1 | small, in `Logins` and `PgCharacterStore` |
| 2 | **F4's fix**: a lost connection drops the lazily written images | F4, which needs no world crash | small |
| 3 | **E**: auction rows in the character's transaction, and waiting out an outage | F5, F6; rows 11 to 13 | medium |
| 4 | **C**: dependencies marked in the engine and the facade, groups taken at the pass | rows 2 to 7, 9, 14 to 17; F8; every world count | medium: the marking is a few sites in `GameWorld`, `Items`, `Shops`, `Shop` and the facade's inventory; the grouping is A's |
| 5 | **D**: the transfer ledger and its audit; the origin counters of §7 | detection of whatever is left, and C's test oracle | small once C marks transfers |
| 6 | **§9's harness**, growing with each step | | medium |
| 7 | **F**'s ids on a tracked list | lineage, a tripwire | later, if wanted |

1 to 3 are faults today and stand on their own. 4 is the answer to the question asked; 5 makes it checkable.

**Residual risk to accept:**

- Loss, not duplication, of what was unsaved when a world dies: up to an autosave interval of play, and whatever stood
  on the ground or in a shop. As upstream.
- Up to 600 ms of autosaves in a Postgres crash (decided, design §7), consistent under C: a lazy commit counts as its
  giver's commit only once the log holds it (§13, Saving).
- Mints and logic dupes that involve no second character: D's counters show a rate, nothing proves them.
- A staff grant or wipe not yet saved when a world dies is undone.
- Until C is in: every one-sided row of §4, for anyone who can make or await one world's death.

**Decisions for the user:**

1. Build C (dependency-ordered saves) as the fix, or B (a forced joint save at each cross-player transfer) as the
   simpler, eager form that needs every site found.
2. When a giver cannot be saved for a reason that is not an outage: hold its receivers' saves until an operator acts
   (no dupe, but a broken character can keep others from saving), or let them through and write the transfer to the
   ledger as a known possible duplicate.
3. Whether the autosave interval on the Radium realm comes down from 300 s meanwhile (it is the window's length;
   60 s costs 33 lazy saves a second a world, measured as met), until C is in.
4. Whether unique ids are wanted at all, and for which items.
5. Whether a staff change to a player on another world is refused (as the tools refuse a player online) until the
   bus carries it (F7).
6. Whether 1 to 3 and each later step enter the deviation register: none changes what a player sees, but each differs
   from upstream's persistence, as `D-lazy-autosaves` does.

## 11. Decisions taken (the user's, relayed by the lead, 2026-11-17)

- **What stood on the ground or in a shop's stock when a world dies is gone**: "It is authentic and intended that the
  ground items and shop stock reset when the world restarts, and a crash fits." A giver's commit never waits for a
  taker.
- **A character that cannot be saved does not hold others' saves**: "That would lead a rare bug in 1 player into data
  loss for others." The others are let through, the transfer is recorded as a possible duplicate, and an alert is
  raised.
- **No stored unique item ids.** The autosave interval stays as it is.
- An outage of the database is still waited out.
- Open, as suggestions for discussion: a log of every inventory movement, item ids kept in memory only, the ledger as
  a file on disk, and a database part beside it (§14.6).

## 12. What is built: the save faults (step 1)

| Fault | Now | Register row | Tests |
|---|---|---|---|
| F1 | Saves asked for together are a group: the pass takes a group only when every member's save is in it (`Logins.holdUnready`), and the store commits it in one transaction on the lowest of its characters' lanes, the other lanes held at a barrier until it has (`PgCharacterStore.Group`). An outage fails the whole group, which is asked again whole; until each cluster of it commits, none of its characters is written without the rest (§14.4) | `D-joint-saves` | `JointSaveTest` (one transaction across lanes, by each row's `xmin`; an outage writes nothing; order kept; after an outage, a member alone or with a newcomer refused, each cluster asked again on its own, a dropped member left out), `ClusterOutageTest`, `SaveFaultsLiveTest`, `WorldDeathTest` |
| F2 | A save other than the periodic one asked for while one is being written is taken once that one is (`Player.saveAgain`) | `D-forced-save-retaken` | `SaveFaultsLiveTest` (the first save held on a row lock, the trade made meanwhile) |
| F3 | A refused save is asked again every ten seconds of game time, with an `ALERT` line each time and the gauge `fastrsc_saves_failing`; a logout completes only with it | `D-failed-save-retried` | `SaveFaultsLiveTest` (a constraint that refuses one character) |
| F4 | A character's stored image is read again before its next write after a commit of it failed, or after a lazy commit once any of the store's connections was opened anew | `D-lazy-autosaves` (extended) | `JointSaveTest`: with the read taken out the test fails, the item the lost save had removed staying stored (5 slots for 4) |
| F5, F6 | Each auction house operation is one transaction of its rows and its player's character, what it pays held aside until it answers, a lost answer settled from the operation's mark (`docs/auction-house.md`) | `D-auction-operations` | `SaveFaultsLiveTest` (a listing, a purchase with the seller's claim, a collection: each one transaction with its player), `AuctionStoreTest`, `SharedAuctionTest`, `AuctionDeathTest` |
| F7 | The store's removal and amount change of a stored item lock the session and are refused while any world holds it | `D-stored-writes-held` | `JointSaveTest` |
| F8 | The stop asks again, five times two seconds apart, for the saves the store refused, and names who is left unsaved in one `ALERT` line | `D-stop-saves-retried` | `SaveFaultsLiveTest` |

Per the second decision of §11, a group is all-or-nothing only against an outage. When one member cannot be written
for another reason, the store writes each member alone, so the rest are saved; the failing one is asked again and
alerted (F3). The other unsessioned staff writes (`moveCharacter` and the security rows) are as they were: they move
no items.

**Nothing a player sees moved.** At `5b08d41` (step 1's code; the later commits add tests and this file): every
module's tests with no skips (server 275, content-api 64 and its Cabbage test, content 1, harness 99, rerecord 19,
backbone 139, deviations 7), the differential 143/143, and 19 corpora replayed (`--fresh-loaders --jobs 2`, the shared
slots). Each has the non-clean files and first ticks of the lead's runs of `main`'s parts: 15 as the `u160` run
(shakeout 210/210, exit 226/226, rev203 49/49, rev235 131/131, staff 14/14, explorer4 48/48, `d34afa26b` rev38 and
rev69 49/49, `d34afa26b` hostile 38/38, `b62470c93` hostile 36/38, `cda2d0c3c` hostile 1/1, the facades 12/14 and
13/14, explorer3 245/287, explorer6 63/77), and explorer5 118/126, explorer 158/178, the 235 explorer 190/213 and the
203 explorer 186/213 as the `upfixes2` run, whose two more files each are U155's (`docs/plan.md`). The full corpus
(1,077 files) was not replayed.

**The persistence bench before and after** (`docs/persistence-bench.md`'s bench: 2,000 players, the stock 300 s
autosave, lazy autosaves on; `main` at `02185ff`, then the branch, one run each, one after the other on the shared box
at a load of 15 to 18 with replays running beside them):

| Window, 300 s | Saves/s | Save p50 / p99 | Saves/tx | Tx p50 / p99 | Tick mean / p99 / max |
|---|---|---|---|---|---|
| `main` | 10.04 | 7.15 / 265.5 ms | 1.20 | 6.91 / 257.1 ms | 50.2 / 80.9 / 91.4 ms |
| branch | 10.10 | 7.80 / 536.4 ms | 1.19 | 7.26 / 485.8 ms | 53.1 / 94.5 / 124.0 ms |

The throughput and the medians are the same, and so is the database's work: 12,653 and 12,608 round trips on the
store's lanes, 3,348 and 3,440 WAL flushes, 55 MB of WAL and 10 MB of table pages each (Postgres's own `pg_stat_wal`
and `pg_stat_io`), 1.20 and 1.19 saves a transaction. What moved is how long every round trip took, on every thread,
the ones neither step touches included:

| Mean round trip in the window | `main` | branch |
|---|---|---|
| The heartbeat (one a second, the same statement) | 2.37 ms | 4.03 ms |
| The game logs | 2.29 ms | 3.66 ms |
| The store's lanes (the saves) | 2.63 ms | 4.37 ms |
| The store's logins (reads and claims) | 4.17 ms | 8.96 ms |

The logins' claim p99 went from 163 to 541 ms with them, and the refusals of the churning clients' logins as already
logged in (a session still held by its final save) from 18 to 68. The database answered everything more slowly in the
second run, whose window ended at a load of 19 against 13.6. The tick waited on the database in neither run (no round trip on the game thread or on the events
it awaits); its 3 ms more is the server's CPU, 82 s against 75 s for the same work, which a busier box gives the same
code. Nothing in the pair points at the groups, and since that run step 3 took out the one way they could have reached
the tails: a group no longer holds its characters' other lanes while it commits (§13). Neither run logged a refused
save.

**The pair on a quiet box** (`main` at `02185ff` against the branch at `5cdcd671`, the audit log on, each twice,
alternating, at a load of 3 to 4): the first three runs agree, `main`'s two against the branch's first, at 10.0 saves a
second each: save p50 6.70 and 6.74 ms against 6.80, p99 350 and 469 against 384; tick mean 32.8 and 32.1 ms against
31.2, p99 50.2 and 48.6 against 47.0; Postgres's CPU 3.64 and 3.56 s against 3.47; WAL 27.3 and 27.0 MB in 2,894 and
2,978 flushes against 27.9 MB in 2,988. The branch's second run met the box's load climbing to 12 (the heartbeat's round
trip 9.5 ms against 0.7 to 2.1) and is not comparable. The groups, the links and the audit log cost nothing measurable.
The kernel's count of bytes the database's processes wrote, which an earlier reading of the first pair took for the
disk's sharing, follows neither the jar nor the box: 82 MB for `main` and 3.65 GB for the branch then, 2.7 and 3.2 GB
for `main` and 76 and 80 MB for the branch now, for the same writes by Postgres's count.

## 13. What is built: the killed-world fixture and the linked saves (steps 2 and 3)

`KilledWorld` (`backbone/src/test/java/fastrsc/backbone/engine/`): a world in a JVM of its own on the test's Postgres,
booted with the deployment jar's content, Uranium or, where a path needs it, Coleslaw. Characters get their tiles,
levels (with the experience the level starts at), staff groups, iron man modes and items in the database before the
boot; players are driven over real sockets as the custom client, their server indices read from the world, a talk to an
NPC walked first by a route to a tile it can be talked to from, as a client walks, since the server follows the NPC only
in a straight line (`KilledWorldTalkTest`); `kill()` is `SIGKILL`; `stored(item)` counts the realm's characters and the
auction house's unsold listings and unclaimed claims. In each case the item passes, the receiver leaves (its final save
commits), the world is killed and the realm counted.
`WorldDeathTest` holds the first four rows, `WorldDeathPathsTest` the rest:

| §4 row | Path | Case | Result | Runs |
|---|---|---|---|---|
| 1 | Trade | the kill 0, 150 and 600 ms after both confirms | stored once each time; at 600 ms one transaction wrote both | 9 of 9 |
| 2 | Duel stake | the stake lost at the death, taken by the winner, who leaves | the death's two saves one transaction; stored once | 8 of 9 |
| 3 | Drop | taken by another once public (70 s), who leaves | stored once; the dropper saved without it with the taker | 9 of 9 |
| 4 | Drop in a loot-sharing party (Coleslaw) | another member takes it at once and leaves | stored once | 9 of 9 |
| 5 | Telegrab | another's public drop grabbed from the next tile | stored once | 9 of 9 |
| 6 | Death to a player | a kill in the wilderness, the killer takes the coins and leaves | stored once | 8 of 9 |
| 7 | Death to an NPC | a goblin's kill, the coins taken by another, who leaves | stored once | 8 of 9 |
| 9 | Shop | one sells to Lumbridge's general store, another buys it and leaves | stored once; the seller saved without it with the buyer | 9 of 9 |
| 14 | Use on a player | a gnome ball thrown, the catcher leaves | stored once | 9 of 9 |
| 14 | Use on a player (Coleslaw) | Shield of Arrav's certificate handed by an iron man, the other leaves | stored once | 9 of 9 |
| 15 | Cracker | pulled with a player at another address, who leaves | the cracker or a hat stored, never both | 9 of 9 |
| 16 | Party chest | Seers' chest switched on by staff; the item laid in the hall, another takes it and leaves | stored once | 9 of 9 |
| 17 | A plugin's take | flour another has just dropped, still its own, taken in a pot (`PotFlour`), the taker leaves | stored once, as the pot of flour; the dropper saved without it with the taker | 1 of 1 |

Nine rounds of both classes: three on the event's fix (`582f2052`, the fixture changing between them), one in
`verify.sh`'s tests on the audit log's merge (`9a755ff9`), two on the fix of a link's save (`63cb3650`, the second in
`verify.sh`'s tests), two on the store's fix (`5cdcd671`, the kill case's fixture changing between them) and one in
`verify.sh`'s tests on it. Every failure was the fixture's and is fixed in it:

- the duel's winner asked for the stake on the loser's starting tile and was not given it, once; it now walks to where
  its client sees the stake lie and takes it there;
- the NPC's victim was set to 10 hits with 14,000,000 experience, so its first experience made it 85 and it lived,
  once; a skill now gets the experience its level starts at;
- the kill's loot case failed once in a run of `WorldDeathTest` alone, its world's files not kept (the killer then
  had 10 hits against a victim of 99 attack and strength, which hits back); then, with the killer at 99 hits and the
  victim at 10, their levels were too far apart for the wilderness, so no kill came and the killer logged out without
  the coins (that run's audit log holds the logout and no death's pile), in one round and two runs of the case alone.
  Both now have 99 hits at most, so their levels stay equal and the victim, at one, cannot kill the killer, who logs
  out only after the kill; the case passed three runs of its own, round eight and `verify.sh`'s round.

The cracker had timed out once before these rounds, its puller told nothing at all and the world logging nothing after
its boot: the plugin messages both players before any pack changes, and nothing of it showed, so the hand-over's
linking, which acts only once a pack changes, had not been reached. It passed every round, in 10 to 15 s.

Not driven: row 8 (sources, nothing to link), row 10 (one character), rows 11 to 13 (the auction house's tasks, each
with its rows and its player's save in one transaction on a live world, `SaveFaultsLiveTest`), row 17's makings (the hopper,
the Legends bowls and ashes), row 18 (staff tools) and the receiver's hop to a second world.

**Nothing a player sees moved.** At `5cdcd671` (step 3, the audit log merged in, and the two fixes the corpora found,
below): every module's tests with no skips (server 283, content-api 64 and its Cabbage test, content 1, harness 99,
rerecord 19, backbone 151, deviations 7), the differential 143/143, and 21 corpora replayed by `verify.sh`
(`--fresh-loaders --jobs 2`, the shared slots), each with exactly the non-clean files and first ticks of `main`'s: as
the lead's `u160` run shakeout 210/210, exit 226/226, rev203 49/49, rev235 131/131, staff 14/14, explorer4 48/48,
`d34afa26b` rev38 and rev69 49/49, `d34afa26b` hostile 38/38, `b62470c93` hostile 36/38, `cda2d0c3c` hostile 1/1, the
facades 12/14 and 13/14, explorer3 245/287, explorer6 63/77 and the full corpus 1,073/1,078; as the `upfixes2` run
explorer5 118/126, explorer 158/178, the 235 explorer 190/213 and the 203 explorer 186/213 (two more files each than
`u160`'s, U155's); and explorer7 107/118, as `main`'s own replay at `02185ff` (round seven's nine by design, U155's
`season7-001` on Cabbage at 2459 and U152's take in `aim7-028` on Cabbage at 4250).

**What the corpora found.** Two faults of step 3's first cut, each fixed and its corpus replayed clean:

- *A link's save did to the player what upstream's save does.* Upstream makes no such save, and `toRow` puts the spell
  timer and the OpenPK points into the live cache and sets the quest points, while the store's answer updates the
  staff index, tells the other worlds of the account and runs a waiting rename. The shakeout's 21 hand-over files
  (crackers, presents and holiday drops) diverged on the players' cache digest. A link's save now writes the row only
  (`63cb3650`, `HandoverLinkLiveTest`).
- *A group waited for its own commit.* A trade and a logout in one tick put the player's save and its logout's in one
  pass, both in the trade's group; the second write found the group's own commit as the character's earlier one and
  waited on it, so the lane stopped for good, every save on it with it, and the game thread waiting on one.
  `d34afa26b` hostile's `trade-logout-same-tick` files hung on it. A group now never waits for itself (`5cdcd671`,
  `JointSaveTest`).

**What step 3 built** (register row `D-handovers-saved-together`, with `D-joint-saves`): §14.2 and §14.3, with these
particulars.

- *Marking.* Every engine site where an item leaves a pack for the ground calls `GameWorld.left` (a drop, a worn
  item's drop, a death's piles, a duel's stake, an item that found no room, a thrown or fired missile, coins from OpenPK
  points with no room for them): the ground item keeps the player and the save pass. A take (`Items.groundItemTake`)
  and a telegrab (`Magic`) call `GameWorld.took`, which links the taker to that player unless it has left or a save of
  a later pass has committed. A shop keeps its players' sales (`Shop.sold`) until each seller is saved and the shop
  holds none of the sale. A purchase takes from the sales of the item the shop still holds, oldest first, and then
  from the shop's own stock, and links the buyer to the seller of each sale it takes from that has not been saved since
  (`Shop.bought`, §14.2).
- *The facade.* `Inventory.add` and `remove` link the pack's owner with the player the running script acts for
  (`Script.acting`); a ground item made by such a script is taken to have left that player's pack, and one such a
  script takes away (`GroundItem.remove`: a pot used on flour, a ball or a god cape picked up by its plugin, logs lit) is
  that player's take, linked and logged as the engine's is (`GameWorld.took`). A plugin event
  (`GameTickEvent`) keeps the player whose script, or whose event, made it and runs as acting for that player
  (`Script.actingFor`), so a hand-over from a delayed event links the two as well: a gnome ball's landing
  (`BallProjectileEvent`), a party chest's laying of the item (`SingleEvent`). The facade's `Bank` links nothing; no
  plugin was found changing another player's bank (§14.6).
- *Saving.* A link joins the two players' joints and marks the joint linked; the next pass queues a save of the
  periodic kind for each member without one, after the pass's shuffle so the draws of login order are upstream's, and
  a member whose save is still being written is taken again when it is (F2's way). All the joints a pass takes are one
  group: one transaction, which waits for the log whatever its saves are (`PgCharacterStore.saveAll`). A member's commit records the pass it
  covered (`Player.committedPass`), which `took` and the shop compare with, once the commit is durable: one that waited
  for the log at once; a lazy one once the store finds the log holds it, by a later commit that waited for the log on
  the same connection, or by the log's flush position, read on that connection after each heartbeat, passing a mark
  read there after it (`CharacterStore.Asked.durable`). A lazy commit whose connection was given up before either is
  never counted, since a crash of the database that ended the connection may have lost it: a take of what the giver
  dropped before it then links the taker, so the giver's next save, written against what is stored, goes with the
  taker's (`LazyAutosaveCrashTest`: the crash kills every process of Postgres just after the giver's lazy autosave). A link's save is one upstream does not
  make, so it writes the row and does nothing else upstream's save does to the player: the spell timer and the OpenPK
  points go into the row's cache and not the player's, the quest points are not set, and the staff index, the account's
  news to the other worlds and a waiting rename wait for the player's own next save (`HandoverLinkLiveTest`). A link's
  save the store refuses is asked again as a link's.
- *The store.* A group no longer holds its characters' other lanes until it commits: a marker on each of those lanes
  tells it the character's earlier writes there are done, and only a later write of one of the group's own characters
  waits for its commit (`Held.pending`). A character twice in a group, its save and its logout's in one pass (a trade
  and a logout in one tick), waits for its earlier groups once and never for its own group's commit.

## 14. Transfers that are wholly done or wholly undone (the design; §13 and §14.6 say what is built)

### 14.1 The rule

After an item has passed between two characters, neither is committed without the other until a commit holds both. A
world's death then leaves the transfer wholly done or wholly undone: no duplicate, and nothing vanishing from a
player's pack that another player is stored as never having given. This is the symmetric form of §8's option C.

**Does an ordered save let items disappear?** In §8's one-way form (the giver first), yes, in one case: G drops, R
takes, G's autosave commits, the world dies before R is saved. G is stored without the item and R never took it. That
is what a crash does to any pickup, but it is a loss that follows a transfer. The symmetric rule removes it: once R
has taken what G has not yet been committed without, G's autosave carries R. What can still be lost is what the
decisions of §11 accept: an item that was on the ground or in a shop's stock when the world died, and a player's own
unsaved play.

### 14.2 What links two characters

A link is made on the game thread, with no I/O:

| Transfer | Link |
|---|---|
| A trade's end, a duel's stake | both, as built (§12) |
| A hand-over through a plugin (use on a player, a cracker, a present) | both: the facade links the acting player with any other player whose inventory or bank its action changes |
| A ground item taken by another than the character it left | taker and giver, if the giver has not been committed since the item left it |
| A shop's item bought that a player sold | buyer and the seller of each sale the purchase takes from, if not committed since that sale |
| A party chest, the hopper | as a ground item: the item made carries the character it came from |

An item that leaves a character for the world carries that character and the tick (two fields on `GroundItem`; a
short list per shop and item id of sales above the base stock, pruned as the sellers commit). A giver committed since
then, durably, needs no link: the item was the world's when it was taken, and the taker's gain stands or falls alone, as an NPC's
drop does. A giver that has left the world is linked until its final save is answered (it is `departing`, §15), and
its takers' saves wait for that final row; once it is answered the giver is committed. So **the giver's commit never waits for a
taker** (§11), and most drops never make a link: a plain drop is private for 64 s, and the common case of nobody
taking it costs two field writes.

The facade's rule is deliberately broad, so that no list of plugin sites has to be kept: a link too many costs one more
character in a transaction, never correctness. NPC drops and world spawns carry nobody.

**Which sales a purchase takes.** A shop's stock of an item is one count, so which unit a buyer gets is the server's
choice; the shop keeps how much of each player's sale it still holds and gives a purchase the oldest sales first, then
its own stock, and a restock that lets one go above the base takes the oldest sale's (`Shop.decayed`). The buyer is
linked to the sellers of the sales it took from, and to no other seller of the item: a unit of a sale it did not take
from is still in the shop, so a crash takes it with the shop's stock whichever of its seller's saves stands, and the
seller rolled back to before the sale holds it again without the buyer holding it too. Every unit a buyer gains is
then the shop's own or a sale's whose seller is saved without it in the buyer's transaction, or saved without it
earlier, when it was the shop's (§11). Taking players' units before the shop's own only links more; a decay of a
sale's unit means no buyer holds it. A seller out of the world whose final save is not answered is linked as one in it
(it is `departing`); a buyer who sold the item itself needs no link for its own sale, which its own save covers.
Linking every unsettled seller of the item instead saves each with every buyer: in `ShopResaleSaveRateBench`, groups of
some 500 characters where the sales are bought back as fast as they are made, and 130 times the saves where one sale
in ten is.

### 14.3 When a linked cluster is committed

Linked characters form a cluster (the connected set). The cluster is one group of §12's kind, so it commits in one
transaction or, in an outage, not at all.

- **At the next pass, lazily.** A cluster is handed to the store at the first pass after it formed, without waiting for
  the log's flush when no member's save is a forced or final one. Consistency does not depend on when it commits (until
  it does, a crash rolls all of it back together); committing at once keeps clusters to what one tick links, and makes
  "how long can a finished hand-over still be undone" one tick and a commit.
- **Any member's own save carries the cluster**: an autosave, a forced save, a logout's or a hop's final save (with the
  release, as now; the hop waits for it as it does today).
- **A member whose earlier save is still being written, or waiting out an outage, holds the cluster** until it can be
  taken (F2's mechanism). During an outage clusters therefore grow, by the players who keep handing things to each
  other, and are written whole when the database answers.
- **All of a pass's clusters go as one transaction.** They are being committed anyway, a union of consistent sets is
  consistent, and one transaction holds each lane once instead of once a cluster.
- **A cap.** A cluster that reaches 64 characters between two passes (a crowd on one tile in an outage) is still one
  transaction; the store commits 256 characters in one today. Past 256 the pass splits by cluster, never within one; a
  cluster larger than that is a group of its own (built: `Logins.split`, `LoginsTest`).

How clusters grow if they are *not* committed at once, for comparison: a cluster of k members is committed by the
first autosave among them, after about T/(k+1), and grows at k times the per-player rate r of unsettled hand-overs.
The ratio r·T decides: at §7's likely rates (r·T up to 0.7 at 300 s) clusters stay at a few characters; at the upper
bound (every take request a hand-over, r·T about 13) they would grow to the whole crowd at a busy bank, written whole
at every member's autosave. Committing at the next pass removes the question.

### 14.4 Failure cases

| Case | What happens |
|---|---|
| The world dies before the cluster's commit | every member at its last save: the hand-over undone on both sides |
| The world dies after it | done on both sides |
| The database is out of reach | the cluster waits whole and is asked again whole (built, §12). Its commit may have landed or not, so until a transaction holding all of the cluster's characters commits, none of them is written without the rest, and neither is a character written in a cluster with one of them (a trade after the outage): such a write fails as out of reach and is asked again. Each save names its cluster within the pass's group, so each cluster is asked again on its own; a member whose session the world no longer holds leaves the others' marks (built: `PgCharacterStore.apart`, `JointSaveTest`, `ClusterOutageTest`) |
| One member cannot be written, for a reason that is not an outage | per §11: the others are written, each alone; the failing one is asked again every ten seconds and alerted (built). The cluster's transfers that involve it are written to the audit log as `possible-duplicate` (it gave) or `possible-loss` (it received), with the cluster's number, and settle when its save goes through. If the world dies first, the log names exactly what to take back or give back |
| One member's session is lost alone (not a reap: tampering, an operator's take-over of one identity) | the same: left out, logged |
| A reap | every member's session is lost at once: nothing of the cluster is written, as for a crash |
| One side hops or logs out | its final save is a member's save: the cluster commits with it, the release once that commit is answered. The other world sees the character as the cluster left it. It is out of the world from the pass that takes its final row (§15), so nothing more passes to or from it; one taking what it left before that waits for its final save |
| The other side is on a reaped world | cannot arise: a link is between two characters in one world's memory, and whoever left did so through a final save that carried the cluster |
| A stop | the stop's saves as one group per cluster, each a transaction of its own (built: `Logins.saveNow`); with every cluster committed each tick there is nothing unsettled but the last tick's. A cluster that cannot be written, as one after an outage whose marks the stop's group does not cover, is left unsaved whole and named in the stop's `ALERT` line (F8); one member that cannot be written for another reason is left out as §11 decides, flagged (`ClusterOutageTest`) |

Why a member might fail to save at all: none is known. The candidates are faults in our own store or data, which is
why the decision treats it as a rare bug of one character: a value the schema refuses (a NUL character in a cache
string, an amount past a column's range, two rows for one slot), a deadlock that outlasts its three tries, a row the
game thread cannot build. A full disk and a database shutting down are outages, and wait.

### 14.5 Cost

- **Game thread:** two field writes per ground item made by a player and per take; a list entry per shop sale above
  the base stock; a set insertion per link. Nothing measurable against a 640 ms tick.
- **Store:** per hand-over that links (another player's uncommitted item), two characters in the pass's joint
  transaction, each a row or two changed: 0.16 to 4.6 character writes a second a world at §7's likely rates, 86 at its
  upper bound, lazy, against 8.6 to 9.5 saves a second today and a measured ceiling of at least 1,564. One more
  transaction a tick at most.
- **A flood** (accounts built to hand items round every tick) is bounded by one take a player a tick: the upper bound
  above.
- **A player sees** nothing: no packet, order or timing changes. Every corpus must replay as on `main`.

### 14.6 The ledger: what to log, where, and with what identity

**Built** (register rows `D-audit-log`, `D-handover-rows`; `AuditLogLiveTest`, `AuditToolTest`). The weighing that led
to it follows, with the measured volume in place of the estimate.

- **The file** (`S/audit/AuditLog.java`): `<log_dir>/audit/<world's name>-<yyyyMMdd>-<HH>.audit`, UTC, appended to and
  gzipped once its hour is over (the JDK's gzip: no zstd library is on the classpath, and none was added). On by
  default (`audit_log: false` turns it off); `audit_movements: true` adds stage two. The game thread appends records
  to arrays, and the save pass formats them and hands them to a writer thread of the log's own before it hands its
  saves to the store (`Logins.runBetweenTicks`, `saveNow`). The store's commit of those saves waits for that flush to be
  written (`CharacterStore.AuditBarrier`, `PgCharacterStore.commit`); a second thread syncs once a second and
  compresses past hours' files a slice a second, one world at a time in a JVM, since every world's hour ends at once
  and a busy hour's file is a second of a core's work. A past hour's file is deleted only once its `.gz` is on disk
  (the `.gz.tmp` forced, renamed, the directory forced); a `.gz` is only ever replaced whole by a rename, never
  appended to in place; and a source found again after a death, whose start the `.gz`'s last members already hold
  (the most of them that, in order, have the CRC-32s and lengths of the source's consecutive parts from its start), has
  only the rest compressed, nothing when there is no rest, as a boot within the same hour may have written on after
  it, perhaps more than once. The
  writer's hour never goes back with the clock, and a boot queues only the hours before its own, so no hour queued for
  compression is written to again. `AuditTool` reads a plain hour past what its `.gz`'s members hold, and for one gone
  since it was listed, what its `.gz` gained since it was read; it checks each member against its
  trailer and reports a broken one (`BROKEN`), reading on at the next whole member, and leaves out the broken one's
  lines when that member starts with them, as an append killed and retried left it. A write that
  fails is an `ALERT` line and `fastrsc_audit_write_failures_total`, and is tried again; nothing throws into the game,
  and nothing waits for Postgres.
- **A line** is tab-separated: kind, wall clock at the write (epoch ms), save pass, world number, then
  - `H`, one side of a hand-over, and `M`, a change at a funnel (stage two): character id, name, container (`I`, `B`,
    `E`), item id, noted, signed amount, cause, pairing number (0 on `M`). An `M` line's cause is the script, event or
    packet that made the change (`Fishing.onOpLoc`, `CombatEvent`, `BANK_DEPOSIT`);
  - `F`, a hand-over one of whose sides could not be saved: as `H`, then `possible-duplicate` or `possible-loss`, the
    cluster's number and the other character's id;
  - `T`, a save taken: character id, name, `save`, `autosave` or `logout`, the cluster's number, its members, and with
    stage two a sum of what the character holds; `A`, the store's answer: `committed`, `refused`, `unreachable` or
    `session-lost`, the cluster's number, the reason; `C`, a cluster the store split: who was committed, who refused;
  - `B`, a boot, and `Z`, a clean stop. A boot with no stop before it followed a death.
- **Pairing numbers**: a trade's, a ground item's (`GroundItem.number`, given when it leaves a pack or is taken), a
  shop sale's (`Shop.Sale`, which now also keeps how much of the sale the shop still holds, so a purchase is taken
  from players' sales oldest first and the rest is the shop's own stock), a script's hand-over, an auction's id. They
  start from the boot's clock, so a later boot's are all higher.
- **Rows** (`V13__handovers.sql`, the user's addition): one row of `handovers` per item passed from one character to
  another (realm, world, save pass, pairing, giver, taker, item, noted, amount, cause, time; indexes by giver and by
  taker, a query by item scanning the months it names). A row rides on the taker's next save (`CharacterStore.ToSave.handovers`) and is written in that save's
  transaction, the joint one where the two were linked. A hand-over whose giver was already saved, so that no link
  was made, gets its row too, with the taker's own next save: the giver's loss is stored already, and the row is then
  stored exactly when the taker's gain is, so the table is complete for a query by character or by item. A save the
  store refuses keeps its rows for the next. An auction's purchase has a row; its payment does not (the claim row
  holds it).
- **The reader** (`S/audit/AuditTool.java`, `java -cp <jar> fastrsc.server.audit.AuditTool <dir> <world> [--from t]
  [--to t] …`): `trace`, `cluster`, `conserve`, `check <character>` and `check all`, as below. `check` works on the
  sum in the `T` lines: it is linear in the amounts, so between two committed saves it must move by the sum of the
  `M` lines between their takings; a difference that is one item's is named with its amount.
- **Not covered by a funnel**, found and left: content that sets an amount or a noted flag on a slot's item in place
  (`A/model/container/Item.setAmount`, `ItemStatus.setAmount`, `setNoted`; the one caller found, `Crafting.java:1261`,
  sets a new item's); an NPC's lost arrow, which is nobody's. `check` shows any such change as a span that does not
  add up. The facade's `Bank` does not link a script's change of another player's bank (§14.2 says it should); no
  plugin was found doing it.

**An audit log file per world, on disk: yes, and it is required by §11.** "Let through and log" needs a record that
does not depend on the write that is failing. A file is always writable, costs sequential I/O only, and adds nothing to
the database's log. One file per world and hour, append-only, compressed when rotated.

- **Write path.** The game thread appends a fixed-size record to a ring buffer and hands each pass's lines to a writer
  thread, which writes them in order; the store's commit of a pass's saves waits until the lines handed before they were
  asked for are written, and a second thread syncs once a second. So what a committed save covers is already in the
  operating system's hands when the commit is sent, and the game thread never waits on the disk: `kill -9` loses the
  lines handed and not yet written, which no commit covers. That is the tick being played, and while the disk holds the
  writes every flush since, up to 64 MiB, past which a flush waits for the writer. A box's power loss can lose up to a
  second of lines, with up to 600 ms of autosaves, which the same decision already accepts.
- **Lines.** Tick, world, character, container, item, amount in or out, cause (drop, take, trade, stake, shop sale,
  shop buy, death, use on a player, bank, auction, staff, made, used up), and a **pairing number** shared by the two
  sides of one hand-over: the trade's, the ground item's, the shop lot's, the auction's. Then, per save: a line when the
  pass takes it (the character, the cluster's number, the members) and a line when the store answers (committed,
  refused, split). A boot after an unclean death writes "the world's ground and stock of instance N are gone".
- **Reading it.** A movement counts as stored only if a later "committed" line of its character covers it; lines after
  a character's last committed save before a death are void. With that, the file alone answers every question below.

**Every inventory movement, not only those between players: yes, in two stages.** The first stage is the hand-over
lines and the save lines above: a few to a few dozen a second a world, and what §11 needs. The second is every change
at the inventory, bank and equipment funnels (skilling, eating, alchemy, smithing, runes, ammunition).

- *What the second stage buys:* per character, the sum of logged movements between two committed saves must equal the
  change in what was saved. A difference is a movement nobody logged, which is either a funnel we missed or an item
  that appeared: this is the only check here that can catch a duplication bug in content (a mint), which no save
  ordering prevents. It also makes per-item conservation over a period computable: sources, sinks and the balance.
- *What it costs, measured* (the load bench of `docs/performance.md`: one Uranium world, 1,995 of 2,000 clients in,
  the default mix, a 300 s window, stage two on; the box at a load of 11):

  | | Lines/s | Bytes/s raw | Bytes/s gzip | A day raw / gzip |
  |---|---|---|---|---|
  | Stage one (`H`, `T`, `A`) | 22.6 | 1,411 | 255 | 122 MB / 22 MB |
  | Stage two (`M`) | 44.7 | 2,872 | 245 | 248 MB / 21 MB |
  | Both | 67.3 | 4,283 | 502 | 370 MB / 43 MB |

  Stage one by kind: saves taken 8.5 a second and their answers 8.5, hand-over sides 5.6 (a trade's 5.25, a death's
  pile 0.37). Stage two by cause: bank deposits 11.5, fishing 9.7, mining 8.2, the trades' funnel lines 5.25,
  pickpocketing 4.9, stalls 1.4, items taken 1.3, woodcutting 1.0, bones buried 1.0, combat 0.35, eating 0.11, the rest
  under 0.1. A line is 64 bytes. Thirty days of five such worlds are 6.5 GB compressed. The bench's mix has no
  smithing, cooking, crafting, magic, ranged or shops, and none of its 59,326 drop requests removed an item, so a live
  world of that size is above this; the 300 to 1,000 lines a second estimated before the funnels logged would be 1.7
  to 5.5 GB a day raw at 64 bytes, a tenth of that compressed.
- *On the game thread:* an append to arrays per line and a pass's formatting; the `write` is the writer thread's. In the run above no frame of the log is
  among the game thread's execution samples (every 10 ms), the between-ticks phase is 0.02 ms a tick, and the tick's
  mean is 42 ms. `check all` over the run's file finds every one of the 2,000 characters' spans between committed
  saves explained by the logged changes.

**Item ids kept in memory only: no, a pairing number instead.** An id would be assigned when a stack is loaded or
made and carried while it moves. In this engine a move is not an object changing hands: `Items.inventoryAdd` takes an
item's type and amount, a trade's offer is a copy, a ground item and a shop's stock are other types, and content makes
`new Item(id, amount)` freely in 472 plugin files. Carrying an id through all of that is a change to every one of those
signatures, and it would still break wherever content rebuilds an item. What the id is wanted for is linking the two
sides of a hand-over and following an item through a chain of them; the pairing number does the first exactly, and
the second follows from it: a trace walks from a line to its pair, then to that character's next line of the same item.
For stacks an id helps even less: coins merge, and a merged lot is a plain amount (§8, F). Following a duplicated
million coins forward is a flow question over the same lines (who was paid by whom after tick t), which needs no lot.
Ground items do get a number, since the engine already holds each as an object.

**A database part: hand-over rows, built at the user's word; the weighing was "not now".** With the committed lines in the file, nothing essential needs the database. What rows
would add: SQL for an operator without a tool, and exactness for free (a row in the save's transaction is stored
exactly when the save is). What they cost: for every movement, 500 rows a second a world is 43 million rows a day, far
more than the characters' own writes; for hand-overs only, little (0.1 to 5 rows a second), but a second place that
can disagree with the file. If operators later want the conservation check in the admin API, hand-over rows written in
the cluster's transaction are the form to add; the file stays complete either way.

**The tools** (one command line over a world's files and a time range):

- `trace <character> <item> [tick]`: back to where the item came from and forward to where it went, pair by pair.
- `cluster <number>`: the transfers of a cluster flagged `possible-duplicate` or `possible-loss`, the members' save
  outcomes since, and what to take back from whom: the operator's worklist after an alert or a death.
- `conserve <item> <from> <to>`: per item, what was made, used up, lost to the world, and passed between characters;
  between characters, what came in durably against what went out durably. In above out is a duplicate, by the pairs
  that show it; out above in is a loss, or an item the world kept when it died.
- `check <character>`: the saved-to-saved balance of stage two, within a session: a logout's save ends one, and so does
  a save answered `session-lost`, since what the character is stored with may change before it logs in again, on
  another world (a hop) or by an operator. Each
  committed answer is matched to its own save's line by run, pass and cluster: a pass number starts over at each boot,
  and an auction house operation's answer, whose rows' line carries no sum, comes at a pass a save's may share.

**Recommendation among the three forms asked about** was: log everything, to the file, in the two stages above; no
database rows for now; hand-over rows in the cluster's transaction only if SQL access is wanted later. The user chose
the rows as well.

### 14.7 Tests

`WorldDeathTest`'s open cases turn round (stored once), with the kill at a random tick over many rounds on each path;
the remaining paths of §13 are added as the fixture learns to drive them; a cluster member made unwritable shows the
others saved, the alert, and the log's `possible-duplicate` lines, and the `cluster` tool's worklist is checked
against what the store then holds. The soak of §9 runs the load generator with a hand-over activity and a world killed
every few minutes, `conserve` after each.

Built: `WorldDeathTest`'s cases turned round and every path of §13's table added, the trade's kill at three moments
after the confirms; a shop's resale with two sellers, the buyer saved with the one it took from
(`WorldDeathPathsTest`), and the resale's saves crashed after every step and pass of eleven scripts (two sellers, a
partial take, a restock's decay between the sale and the buy, a seller logged out, the buyer a seller too), every pass
either lost whole or committing with any set of autosaves due, each crash checked for a unit stored twice against
every history of which units the shop let go and sold, and for a hand-over whose seller was saved without the buyer
(`ShopResaleCrashTest`); the unwritable member, its alert, the flagged lines, the split's line and the `cluster` tool's
worklist before and after its save goes through (`AuditLogLiveTest`); the tools over a written file (`AuditToolTest`).

The kill at a random tick (`RandomKillTest`, built). Each round scripts one path on Cabbage `KilledWorld`s: a trade,
a drop taken in a loot-sharing party, a shop's two sales and a buy, a gnome ball thrown, a duel's stake taken by the
winner, an auction house sale bought and collected, one cancelled, a trade whose receiver hops to a second world and
trades the item on there, a trade whose confirm and an auction listing by the same player come in one write, so in
one tick and one save pass (the shape of the auction house's first review finding), another's drop grabbed by
Telekinetic Grab from the next tile once it is public while a third player standing on it takes it in the same moment
(whoever the world serves first gets it), and a death to a goblin whose pile another takes once its client sees it.
The receiver leaves where its save is the hand-over's.

- **The kill.** A world is killed (in the hop's round either world, the other up to 3 s later) either at a moment drawn
  evenly over the script's length, as its first round measured, and the 1.5 s after; or aimed at one of the path's
  commit points, drawn from those its first round counted, within 50 ms of it or within two ticks. A commit point is
  read from the world's audit log as it is written: every save the pass takes and every auction house operation's rows
  are a `T` line, handed to the log's writer before the store is asked and written out before the store sends the
  commit (`AuditLog.flush`, `PgCharacterStore.commit`), so each new flush of `T` lines is a commit about to be sent. A path's first round runs its script to the end, with no fault, and is
  killed in the 1.5 s after.
- **A fault on the database's side**, drawn before the kill: none; the link cut for 0.3 to 3 s (the worlds reach their
  database through a proxy); a commit answer lost (a deferred trigger holds the next commit that writes a character at
  its commit while the link is cut: it lands, and the world is told the database is out of reach); Postgres
  restarted (each worker has its own, stopped fast and started on the same data and port); or Postgres crashed (every
  process of it killed at once with `SIGKILL`, so a commit that did not wait for the log may be lost, then started on
  the same data and port). The workers' Postgres commits as the deployment's does
  (`synchronous_commit = on`, `deploy/postgresql.conf`), so a crash loses what it loses there: the lazy autosaves and
  the heartbeats.
- **The count.** The worlds are booted again in place of the dead instances (`take_over`), and each item id the paths use
  is counted across every character and the auction house: a trade's, a script's and an operation's exactly as before
  the round; one that can lie on the ground at the kill (the drops, the stake, the shop's stock, the death's pile) or
  that a spell uses up (the grab's runes) at most as often; coins
  exactly, the shop's by the prices its audit log's movement lines show: the seller's first sales as many as its
  stored swords say it made, less the buy if the buyer is stored with the sword. A coin minted anywhere fails the round.

The paths' players' items, tiles and levels are written before each boot. The suite runs two rounds a path;
`-Pfastrsc.kill.rounds`, `-Pfastrsc.kill.workers`, `-Pfastrsc.kill.minutes` (no round begun after them) and
`-Pfastrsc.kill.seed` run more. A round whose script fails before its kill (a restock, a missed click) is still counted
and reported; a quarter of the rounds failing so, or a path whose script never runs to its end, fails the test.
Run once on four workers for 28 minutes (seed 410481396580028): 368 rounds, 40 or 41 a path; 180 kills aimed at a
commit point, 179 drawn evenly, 9 after a first round's end, 72 of all after the script's end; faults drawn: 83 none,
95 cuts, 105 lost answers, 85 restarts (that run did not count which struck before the kill; the report now does).
Every item was counted as its path promises. Three hop rounds' scripts failed before their kill, the second world
refusing the hopping player's login while the link was cut; the hop now tries the login again, as a client would.
Run again with Postgres's crash among the faults, on four workers (seed 1795255009628373156): 300 rounds, 27 or 28 a
path; 151 kills aimed at a commit point, 138 drawn evenly, 11 after a first round's end, 63 of all after the script's
end; faults drawn: 66 none, 64 cuts, 70 lost answers, 44 restarts, 56 crashes, 128 of them struck before the kill.
Every item was counted as its path promises, and no script failed before its kill.

The soak (`SoakTest`, built). A deployment of three worlds, each a `KilledWorld` in a JVM of its own, on a Postgres
of the test's own (`OwnPostgres`) reached through a proxy: Uranium as world 1, Cabbage as worlds 2 and 3, with the
auction house. The load generator's players play every world (`fastrsc.load.Crowd`, a JVM of its own: the bench's
accounts and activities, seeded into the deployment's database, each client from a loopback address of its own, so
that Cabbage's two logins a second an address do not lock a whole crowd out as it logs in again after its world's
death).
Beside them a hand-over activity runs on every path of §4, each in runs of a scripted hand-over between players of its
own, one driver on Uranium and one on Cabbage:

- on Uranium, a trade, a duel's stake, a drop taken once public, a death to a player in the wilderness, a death to a
  goblin whose pile another takes, a cracker, the Seers party chest, a gnome ball thrown, and another's public drop
  grabbed by Telekinetic Grab as a third player takes it;
- on Cabbage, a drop in a loot-sharing party, a shop's two sales and a buy, an auction sale bought and collected, one
  cancelled, a trade whose confirm and a listing come in one tick, and a trade whose receiver hops from world 2 to
  world 3 and trades the item on there.

The receivers' saves are by logout, the hop's by the hop. Once every activity has run once, every interval (drawn
within a quarter of it) a world drawn at random is killed (`SIGKILL`), either at a moment drawn over 8 s or within two
ticks of its next commit point (read from its audit log as the kill harness reads it), after a fault on the database's
side drawn as the kill harness draws it, and taken over: booted again 1 to 5 s later, its new instance reaping the dead
one. After each kill the killed world's ledger is audited from its audit log, and every world's at the end: `conserve`
for each item id the activities use (any pass stored for the taker and not the giver fails) and `check all` (any span
between two committed saves that the logged changes do not explain fails). After each run of an activity, its players
offline again, each item id it uses is counted over its players and, for the auction house's, the house: exactly as
before the run, or at most as often for one that can lie on the ground at a kill, the shop's coins by its audit log's
prices, as the kill harness counts. A run whose world was killed is counted the same way.

`-Pfastrsc.soak.minutes` (8: Uranium's first round of every activity takes some 5.5 minutes, and kills begin after it), `-Pfastrsc.soak.killEvery` (seconds, 60), `-Pfastrsc.soak.players` (the crowd a world,
6), `-Pfastrsc.soak.seed`, `-Pfastrsc.soak.heap` (a world's JVM, 512m) and `-Pfastrsc.soak.dir` (its files: the worlds'
logs and audit logs, the crowd's log, `report.txt`). The suite runs the defaults. Run once for 30 minutes as part of the suites (seed 20261120, 20 crowd players a
world, a kill every 90 s or so): 16 kills (world 1 six, world 2 three, world 3 seven; 8 aimed at a commit point, 8
drawn evenly; faults 2 none, 8 cuts, 3 lost answers, 3 restarts, 14 of them struck before the kill), 158 runs of the
13 activities, 11 or 12 each, 11 of them with a kill of their world. Every count was as promised, and the ledger found
no duplicate and no span the logged changes do not explain. Three scripts failed with no kill of their world: the
shopkeeper busy twice (the crowd talks to shopkeepers too), and a listing whose answer came after the wait. The crowd
ended with 20 of 20 online on each world, 381 logins in all.
Run again for 25 minutes with Postgres's crash among the faults (seed 1795255009628373156, 50 crowd players a world, a
kill every 120 s or so): 9 kills (world 1 three, world 2 four, world 3 two; 3 aimed at a commit point, 6 drawn evenly;
faults 1 none, 2 cuts, 2 lost answers, 1 restart, 3 crashes, 8 of them struck before the kill), 114 runs of the 15
activities, 7 of them with a kill of their world, and no script failed with no kill. Every count was as promised, and
the ledger found no duplicate, no loss and no span the logged changes do not explain. The crowd ended with 50 of 50
online on each world, 604 logins in all.

Not built: a run of thousands of rounds and a long soak, which wait for a milestone.


## 15. Sessions without ghosts: a player is in the world exactly while it has a session there

A player object is in the world (the world list, a region, its events, others' views and friend lists) only between
its join and the pass that takes its final row. Before the join it is a loaded row with nothing anyone can see; after
that pass it is a frozen row waiting for its commit. Nothing ticks, shows or changes a player outside that span.

### 15.1 What the reference does, which fixes the timing

Upstream's logout (`Player.logout`, phase 7 of a tick) queues a `PlayerSaveRequest`; its login thread writes the row
and, on success, stops the player's events, takes it out of its region and the world list and alerts its friends
(`PlayerSaveRequest.java:43-46`, `:60-73`). Live, the thread runs every 50 ms of wall clock, so the player leaves at
some point of a later tick, or never while its save fails (`:51-57`, the log's "phantom player"). The reference in
lockstep, which records every corpus, runs that pass on the game thread between ticks, the auction house first, saves
first within it (reference `Server.java:951-957`, `LoginExecutor.java:111-128`): each logout's row is written and its
player removed at the first boundary after its logout phase, in the pass's shuffled order. That boundary is where
fastrsc now removes the player, whether or not its commit has been answered: the pass hands the batch's rows to the
store, then takes each logout's player out in the batch's order (`Logins.runBetweenTicks`). Where the game thread waits
for the store (lockstep, test mode) each save's answer has run by then, a rename at logout among it, so the order of
everything sent is the reference's (save, rename, removal and the friends' logout lines, save by save). Live, the
player leaves before the answer comes; nothing waits for the commit's latency.

### 15.2 The lifecycle before, and where a player lingered or showed too early

| # | Path | Before | Now |
|---|---|---|---|
| 1 | A logout's final save in flight (the exploit hunt's `LogoutTick`) | in the world list and its region until the commit's answer ran `loggedOut` (`Logins.saved`): ticked for every tick in between (events, poison, a death whose pile is anyone's, packets read), seen by others; the row it was saved with already built, so whatever it lost meanwhile was stored twice | out of the world at the pass that takes its row, events stopped |
| 2 | The final save held for a joint member's save in flight or an auction house operation (`holdUnready`) | in the world, ticked, until the hold lifted and the commit answered | out of the world at its logout's pass; its row taken then, or once its own operation is settled (the only thing that can still change it) |
| 3 | The final save refused, asked again every 10 s (D-failed-save-retried) | in the world for as long as it failed | out at its pass; every try writes the row it left with |
| 4 | The final save meeting an outage (D-postgres-wait) | in the world for the outage | the same |
| 5 | A hop | the new world's claim succeeds once the old world's release commits, before the old world has run the answer that removes the player: the old copy ticked meanwhile | the old world removed it at the pass, before the commit |
| 6 | A hand-over from a leaver | `took` linked no giver that was `removed`, the joint dropped removed members (`holdUnready`, `settleLinked`), a `saveAgain` asked during a logout's save was ignored, so the taker committed alone ahead of the giver's final row | a departing giver is linked; a joint holding one is written with its final save or after its answer (`holdUnready`); its items on the ground keep it as their source until then; an auction house task of a player linked to one waits for it, and a task of a player out of the world is not run, its collection left claimed (`Market.then`). Nothing can change a departing player, so a `saveAgain` on it has nothing to add |
| 7 | A save of a player still in the world refused with `SessionLost` | unregistered forced, ticked until the next logout phase, or, disconnected in a fight, until the fight ended | logged out at once, between ticks, unsaved (D-session-lost) |
| 8 | A login answered whose connection closed before its join | joined with no connection, in the world and seen until the client activity time-out 30 s on; upstream the same (its channel closed before `loadingComplete` attached the player, `LoginPacketHandler.java:552-554`, `RSCConnectionHandler.java:144-150`) | never joins: its events stopped, its host's count down, its claim released (D-closed-before-join) |
| 9 | A join that throws (U161) | forced out by that tick's logout phase: ticked in phase 4 and shown in phase 8 of its join's tick | its data-dependent reads made before anything is published: never admitted, its claim released unsaved; any other throw while publishing departs it at once with a final save (§15.4) |
| 10 | A second login while the first is departing | refused 4: the player was still in the world list | refused 4 while its account is fenced (`Fence`), as upstream refuses while its player is in the list |
| 11 | A stop with departing players | the stop's saves wrote them, still in the world list | the stop's saves write their final rows (`Logins.departingPlayers`); one already released is refused as its session lost |
| 12 | A login loaded before its join | its row loaded and its events registered at the answer (`LoginRequest.java:138-140`), run only in its own tick, after the join; a second login refused while it waits (U1) | kept: nothing of it runs or shows before the join |
| 13 | A connection closed in a fight (`WAIT_UNTIL_COMBAT_ENDS`) | in the world until the fight ends, a minute out of a duel or ten minutes (`UnregisterRequest.java:52-71`) | kept: authentic play, every corpus holds it |
| 14 | The client activity time-out, a kick, a ban, `::kick`'s manual unregister, the appearance screen (U122) | an ordinary logout | kept: they now leave at their pass as every logout does |
| 15 | A fenced world | stops without saving anyone | kept: a departing player's row is not written either |

### 15.3 Where a player is registered

Every structure that holds a player, who puts it there and who takes it out. Before this design the adds were spread
over the login answer, `GameServer.enterWorld` and the moves, the removals over `processLogout`, `loggedOut`,
`notJoined`, `Logins.leaveWorld`, `departed` and the unsaved paths; each failure path had to remember each structure.

| Structure | Holds | Added | Removed |
|---|---|---|---|
| The account fence | every account this world has claimed and not released, by username hash: a login of it is refused 4 | the claim's success (`Logins.claim`) | the release: a claim never admitted, the final save's commit, the session lost |
| The store's held map and the session row | the character this world may write, at its epoch | the claim | the final commit's release, `release`, a reap |
| The membership | the player's place: loaded, in the world, gone | the login's answer (`Logins.answer`, `fromRow`) | departure or an admission that did not happen |
| The event store | the player's events by owner, in insertion order, keyed by name and username hash for de-duplication | the answer's (prayer drain, stat restore, poison), the join's (skull, charge, desert heat), every engine and content event with the player as owner | stopped at departure, out of the store at the tick's cleanup |
| The held joins | the join for the next tick's first phase | the answer | `takeJoins` |
| The world list | slot, list in index order, by hash, the PID order's slot, `byIndex` | admission | departure |
| The session map and `Session.player` | the player's connection | admission | departure |
| The peers and the friend index | what other players' socials read | admission | departure |
| Regions | tile and region lists, from which every view is built | admission and every move | departure |
| Other players' views | their known players | their next update | their next update after it left a region |
| Presence (backbone notices, clans) | friends' lists here and on other worlds, clan members | admission (`Friends.loggedIn`) | departure (`Friends.loggedOut`) |
| The packet filter | the host's count of players, the connection's packet times | the claim's success; admission | the logout phase and departure; the logout phase |
| Login history, pcap, metrics, staff index | the session's record | admission | the final row, the logout phase, departure; the staff index keeps the character |
| Saves | queued saves, joints, the pass's batch, the store's answers | a save asked for, a hand-over | the answer |
| The final row | the snapshot every try of the final save writes | departure | the commit |
| Hand-overs | a ground item's source, a shop sale's seller, a joint | a drop, a sale, a take | the giver's commit, its final answered |
| Trades, duels, fights, follows, parties | partner and opponent fields on both sides | play | the logout phase's resets (`Actions.resetAll`, `resetCombat`, `Parties.removePlayer`) |
| The auction house | its tasks, an operation's escrow (`Player.auction`) | a request | its answer; a task of a player gone is not run |
| Content's holds on a player | a closure, another mob's field | play | none: what they may still do to a player gone is §15.5's |

### 15.4 The lifecycle: one owner each for admission, departure and the final save

A player is in one of four places, and only the lifecycle moves it between them:

1. **Loaded.** Before the answer goes, the row is read into a `Player` with a `Membership` in state LOADED, and every
   read of it that the load, its events and its join make which throws on what the row holds is made (an item id the
   table lacks, a cache value of a type its reader does not take): one that throws refuses that login alone, its claim
   let go, every other login answered as before (`Logins.load`, D-unloadable-character-refused). Answered, its account
   is fenced. It is
   plain data: in no list, region, view or friend list, its events (registered at load, as upstream's are, so the
   store's insertion order and de-duplication keys stay the reference's) are its membership's and never run, since a
   player's events run only in its own tick.
2. **In the world.** Admission is one step at the join, in two parts. *Validation* runs first, on the plain data,
   every read of the join that can throw on what the row holds (the cache's typed values, the unported first-login
   paths), as the answer did, again, since a muted IP may be added in between: a throw there publishes nothing, the membership is closed and its events with it, the claim is released
   unsaved (nothing of the row has changed) and the connection is closed. *Publication* then puts the player in every
   structure of §15.3 in upstream's order (`World.registerPlayer`, `sendLogin`; `GameServer.publish`). A throw in it
   is the engine's, or a read the validation does not cover: the player goes out through the departure at once
   (whose steps take it out of what it was put in and do nothing for the rest) with a final save of what it is then,
   as its join may already have changed it (a worn item it no longer meets the levels for taken off), and its friends
   see it come and go in one tick. A session lost while the admission publishes (a store answer within the join, where
   the game thread waits) takes the player out once the admission is whole, never part way. A connection closed
   before the join is an admission not made (`GameServer.notAdmitted`).
3. **Departing.** Departure is one step at the logout's pass, the reference's boundary (§15.1): the final row is
   taken and the player is unpublished from every structure (`GameServer.depart`: each step idempotent, all run even
   if one throws). Its membership is GONE: its events are stopped, and the event store refuses any new event owned by
   it, so nothing can fire against it. Its account stays fenced. The fence owns the final save: the row, its retries
   and the release. Every failure of the final save is the same retry of the same row: the store's refusal, an
   outage, a lost answer, a synchronous throw of the store call. The fence is released only when the store answers the
   final save committed, or refuses it as its session lost (another world holds it).

4. **Gone.** Released; the account may log in again here or anywhere.

A row that cannot be built, final or not, is a programming bug in memory, not a failure of the store: the world fails
fast (`GameServer.failFast`, D-fail-fast). Under the test capability the tick stops. Live, the world stops ticking and
taking packets and logins, writes every other player but those whose saves go with the broken one's (its joint, which
stays unwritten whole, so nothing passed between them is written on one side alone), logs an alert naming the
character and the exception, and exits with status 70 for its supervisor to start the realm again. Stored data the
login cannot read is input, not such a bug: it refuses that login alone (D-unloadable-character-refused).

The account fence is `Fence` (in `Logins`): each account's entry from the answer (LOADED) through the admission
(IN_WORLD) and the departure (DEPARTING, holding the final row) to its release.

Invariants, checked at the end of every tick on every world (`GameServer.checkMembership`; a disagreement is a
programming bug, which fails fast as an unbuildable row does): a player is in the world list if and only if it is
in its slot, the by-hash index, the session map and the peers, its membership is IN_WORLD and it is not removed; every
player in the world list has its account fenced as IN_WORLD; a fenced LOADED player is in no world structure; a
departing player is in no list or region, its membership GONE, none of its events running, in no trade or duel, and
its final save somewhere (with the store, queued, or waiting to be asked again); and its inventory, equipment and bank
as its final row holds them, which under the test capability stops the tick and live is an alert only, since only a
write through a reference held from before it left can change them, and that write is lost as upstream's is (§15.5).

Hand-overs from a departing player commit with or after its final row (§14, `holdUnready`, `GameWorld.took`,
`Shop.Sale.settled`); an auction house task of a player linked to one waits for its answer; a task of a player gone is
not run.

### 15.5 What can still reach a departed player, and why it is safe

Its events are stopped and no new one can be owned by it. Trades, duels, fights and parties are ended on both sides
at the logout phase. It is in no list, region or index, so no lookup by name, hash, index or position finds it.
What remains are references other objects held before it left: another mob's `following`, `opponent` or
`lastOpponent`, an NPC's target, a closure in another player's event. None of them can take an item from it: a death
needs `loggedIn` (`Death.killedBy`), a trade or duel needs both in the world, a ground item is not its pack. A write
through such a reference after the final row is lost, as upstream's write to a player after its save is; the
end-of-tick invariant (its containers as its final row holds them) shows any that happens in the tests and replays.

### 15.6 Bytes and replays

Nothing here moves a byte of a faithful session: admission publishes in upstream's order, departure happens at the
pass the reference removes the player at, after its save's answer where the game thread waits for the store, and the
events registered at load keep their place in the store. What differs from upstream is only where upstream leaves a
ghost or a phantom: a join that throws (U161: a throw on what the row holds refused before anything is published,
any other departing at once with a final save, where upstream left the player half logged in), a connection closed
before its join (D-closed-before-join), a character whose row cannot be loaded (D-unloadable-character-refused:
upstream answers it a success and its load throws, again at every pass, holding back the logins behind it), an event
made for a player after it left (D-events-end-with-membership: upstream files it under the username hash and runs it
in the next login's ticks), a final save that is slow or fails (D-logout-leaves-at-its-pass), a store call that
throws, asked again as a refused save is (D-failed-save-retried) where upstream's catch drops it, and a save row that
cannot be built or a disagreement of the world's structures, which stops the world (D-fail-fast) where upstream's catch
logs the save's failure and plays on.

### 15.7 Tests

`SaneSessionsLiveTest` (the logout tick, a take from a departing player, a connection closed before its join),
`HopDuringFinalSaveTest`, `JoinContainedLiveTest` (D-unloadable-character-refused), and `SessionLifecycleLiveTest`: a store call that throws
outright at a final save (retried with the same row, the account fenced until it commits, stored once); a join that
throws at every step of validation and publication (no ghost: nothing in any structure, the account in again at once);
a departure that throws as it unpublishes (every other step run, the row written); a save row that cannot be built
(the world fails fast: every other player written, the broken one's joint not, exit status 70); a character whose row
cannot be loaded (an item id past the table, a cache value of the wrong type for the load or the join: that login
alone refused, the next answered, the character in once its row is put right); content reaching a departed player
(an event made for it refused, its pack its final row, a write through a stale reference found by the check); and the
membership invariant every tick of every live test and replay.
