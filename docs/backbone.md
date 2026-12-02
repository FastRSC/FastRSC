# The backbone

Phase 5's foundation (design §7, §8, §9): Postgres persistence on fastrsc's own schema, the cross-world backbone
(accounts, sessions, messaging, socials) and the importer of upstream databases. Module `backbone`, packages
`fastrsc.backbone.*`, on top of `server`'s store and socials interfaces. Postgres is fastrsc's only store (design §7): a
world boots on this module's store and backbone through `DeploymentHost`, one or many per JVM from a deployment config
(`Worlds`, `Main`), and a world on its own through `OneWorld`, this module's store in a database of its own with
`LocalBackbone` (Engine wiring, below).

| Package | Holds |
|---|---|
| `fastrsc.backbone` | `Database` (the pool, transactions, migrations, scratch databases cloned from the schema's template), `Deployment` (realms, world registration), `WorldNode` (one booted world: its instance, heartbeat, reaper, fencing), `DeploymentHost` (a world's store, backbone and fencing), `OneWorld` (a world on its own), `DeploymentConfig`, `Worlds` (the worlds of one JVM, live), `Main` |
| `fastrsc.backbone.store` | `PgCharacterStore`: `CharacterStore` and `AuctionStore` over Postgres, with the sessions |
| `fastrsc.backbone.bus` | `Endpoint` (the bus contract), `PgBus` (outbox table and `NOTIFY`), `MemoryBus` (worlds in one JVM), `NoBus` (a world on its own), `Message` |
| `fastrsc.backbone.social` | `SharedBackbone` (the deployment-wide `Backbone`), `SharedClans` and `ClanStore` (the deployment's clans and their record), `PgClanTables` (a world on its own's clans), `Wire` (what its messages carry) |
| `fastrsc.backbone.importer` | `UpstreamSchema` (the reader), `UpstreamAccount`, `Importer`, `ImportPolicy`, `ImportReport`, `NameChooser`, `ImportCli`, `WebsiteExport` |
| `fastrsc.backbone.admin` | `Accounts` (the operator's account changes), `AccountsCli` (the command line), `AdminApi` (the internal HTTP API, its contract `openapi.yaml` beside it), `Operator` (the tools' deployment from a config file), `Json` |

Dependencies: pgjdbc 42.7.10 and HikariCP 7.0.2; sqlite-jdbc 3.34.0 (upstream's) and MySQL Connector/J 9.4.0 for the
importer's sources, which `server`'s jar leaves out; Bouncy Castle 1.80.2 for the website export; zonky embedded Postgres
19.0 in the test fixtures (`TestPostgres`, which `server`'s tests use too) and MariaDB4j 3.3.1 with MariaDB 11.4.5 for the
tests.

## The schema

The migrations, `V1__schema.sql` (`docs/schema.md`), `V2__map_sessions.sql` (the world map's sessions, the website's since `V9__website_sessions.sql` renamed them) and
`V5__game_log_packed.sql` (the game logs packed, which packs the rows of a database that has V1's `game_log`), run by
`Database.open` under an advisory lock, those a boot finds missing in one transaction, so JVMs booting together migrate
once (`schema_migrations` records each by name and the SHA-256 of its text). A jar refuses a schema holding a migration it does not have (a rollback to an older jar, or two versions at once), naming it, and one where a
migration that ran has another text than the jar's (`Database.SchemaMismatch`, `SchemaGuardTest`); a schema recorded
before the checksums takes the jar's at its next open. The three layers of design §8:

| Layer | Tables |
|---|---|
| Deployment | `realms` (a `smallint` id each, which every realm-scoped row carries); `worlds` (number unique across the deployment, name, realm, the current `instance` from the `world_instances` sequence, `up`, `heartbeat`, and the numbers of the instance's last bus batch and clan write, `bus_batch` and `clan_item`, Messaging below); `ip_sanctions` (each host banned or muted on every world, for good or until a time), `ip_sanction_list` (the hosts kept for good, upstream's `ipbans.txt` and `ipmutes.txt`) and `ip_sanction_imports` (each host a data root's file has given it, so it is taken once); `filter_words`,
`filter_word_imports` and `filter_word_versions` (the chat filter's lists, a row a word, each word a data root's file has
given them, and a version per list); `cache_keys` (every cache key's name and its two-byte id, which the rows hold instead of the name) |
| Account | `accounts` (username unique on `lower(username)` and on its base-37 hash; password, upstream's legacy salt, former name, `rename_required`, created, creation IP; the account's state, the same in every realm: `rank`, `banned_until_ms` (0 none, -1 for good, else the end), the mute keys `mute_expires`, `global_mute` and `shadow_mute` as three arrays through `cache_keys`, and `version`, which each account change moves on, D-account-state); `account_former_names`; `account_friends` (keyed by the other's hash) and `account_ignores` (keyed by the other's hash and `nth`, which of the list's entries of that hash it is, as upstream's list may name a hash twice; `ord` orders it): socials are the account's, in every realm; `sessions` (one per account); `account_recovery` (the recovery questions and a pending change of them, whose time the login reads for the welcome box, with the two passwords before the current one), `account_recovery_attempts`, `account_contact_details`, the account's as its password is; `security_events` (upstream's `player_security_changes`: a row per password change, recovery questions set, changed or cancelled, and contact details set, with the account, the `world` that wrote it, upstream's `eventAlias` as `event`, wall seconds, the IP and a message that holds no password, hash or answer, U113); `login_nonces`; `staff_actions` (each account change with the version it made, and upstream's `staff_logs` rows, partitioned by month) |
| Character | `characters` (one per account per realm, one row: `holder` and `save_seq`, the session check (Sessions, below); tile, login, fatigue, style, quest points, appearance, settings, iron man, the experience cap's first times; the character's own cache keys, quests in their saved order and kill counts in the order first put, equipment, inventory and skills as arrays); `character_banks` (the bank, one row of arrays, written only when it changed); `character_presets` (a row per filled bank preset) |
| Realm | `auctions`, `auction_claims`, `auction_book` (the next ids), `auction_marks` (each character's last operation); `handovers` (an item passed from one character to another, with its world, save pass, pairing number, giver, taker, amount and cause, partitioned by month, D-handover-rows) |
| Clans | `clan_book` (the next clan id), `clans` (upstream's `clans` columns, with each clan's `version`, the count of changes made to it, and `deleted`: a clan its last member left keeps its id, never given again; name and tag unique ignoring case among the live), `clan_members` (by account, one clan each; `ord` keeps upstream's member order, which picks the next leader): the deployment's, across every realm. `name_key`, `tag_key` and `username_key`, each folded as `String.equalsIgnoreCase` compares, which a clan op reads the record by |
| Bus | `bus_head`, `bus_messages`, `bus_state` |
| Import | `imports` (every account handed over, imported or refused, with its provenance; `imports_once`, one imported row per source character), `import_leftovers` (rows with no place yet, as JSON) |
| Game logs | `game_log` (upstream's chat, private message, trade, generic and live feed rows: a view a line a row of `game_log_chunks`, packed and partitioned by day), `abuse_reports` (upstream's `game_reports`); upstream's `staff_logs` rows go to `staff_actions` |

A place of the inventory or bank an item left while the character was offline holds item -1 (`CharacterRows.EMPTY`):
upstream's offline removals delete one row and leave the others' slots (MySqlGameDatabase.java:2117-2128), and the
next save writes the container packed. A row round-trips: `StoreTest` loads every field back as saved, and `server`'s
`SaveRoundTripTest` saves random changes to every container of three characters, loading each back as saved, also from
the database opened again.

## The store

`PgCharacterStore implements CharacterStore, AuctionStore`, one per world.

- **Off the game thread.** Every call runs on a lane picked by the character's username hash: a virtual thread taking
  its queue in order, so calls about one character run in order and different characters in parallel. Each lane writes
  on a connection of its own, outside the pool. Statements are prepared on the server after three uses and cached per
  connection (`prepareThreshold`, `preparedStatementCacheQueries`); batches go as multi-row inserts
  (`reWriteBatchedInserts`). No transaction sets its isolation: read committed is the connections' own, and a snapshot
  sets repeatable read in its first statement.
- **Grouped commits.** The writes waiting at the head of a lane's queue, up to 256, commit in one transaction (`commit`):
  writes that arrive while a commit waits on the log's flush share the next one, and an executor pass, the shutdown and
  the replays' SAVED digests ask for their saves together (`saveAll`). The transaction updates every character's row in
  one batch, each only where its `holder` is this world's epoch and its `save_seq` its image's, writes the banks,
  presets and socials that changed, and commits once. A character whose holder moved has lost its session: left out and
  refused with `SessionLost`, the others committed. One whose save sequence moved (a commit whose outcome the store did
  not know, a lazy commit a crash of the database lost) is read again under its row lock and written against what is
  stored, in the same transaction. Any other failure has the transaction written again one character at a time, so it
  fails only the character it is about. Checked by `BatchTest`: saves asked for
  together in one transaction; one stale epoch skipping only that character; a holder moved under a save in flight
  refusing it; a world that lost its session writing nothing in any write a batch carries; two worlds racing one identity, the claim going on with exactly what the holder
  committed and the holder's other character of the batch committed with it or not at all; a transaction cut short (its backend killed mid-batch) leaving every character at its last committed save.
- **Groups.** Saves asked for together (a trade's two, a duel's two) commit in one transaction whatever lanes their characters are on: the group runs on the lowest of those
  lanes once each of the others has reached a barrier queued with it, which holds that lane until the group has
  committed, so every character's writes keep their order. A group's commit waits for the log's flush, its autosaves
  too. An outage fails the group whole; any other failure has each member written alone, so one character that cannot
  be written does not keep the rest from being (`docs/item-integrity.md` §12). A commit whose answer an outage took
  leaves the save sequence it would have written: the next write that finds it stored writes the hand-overs the world
  asks again only once. Checked by `JointSaveTest`.
- **Dirty tracking.** The store keeps each held character's image as last written, with its save sequence. A save
  writes the character's row in one statement shape, each group of arrays (cache, quests, kill counts, equipment,
  inventory, skills) set only where it differs and kept otherwise, so an unchanged group costs no bytes; the bank's row,
  a preset's and a friend's or ignore's entry only where they differ. `StoreTest.a_save_writes_only_what_changed` checks
  it by each row's writing transaction (`xmin`): a save that changes an inventory slot, a cache key and a quest stage
  rewrites the character's row alone, and one that changes the bank its row too.
- **Friends and ignores by entry.** A friend is keyed by the other's hash, an ignore by the other's hash and which of
  the list's entries of that hash it is (upstream's list may name a hash twice, Social.java:39-42). A save writes the
  entries its player added, took off or changed, matched against the image by hash: an ignore kept is never rewritten
  for a place that moved up, since its `ord` only orders (an entry added goes after every other, one taken off leaves a
  gap). So an entry another world's rename moved to the new hash is never put back: a lister whose memory still holds
  the old name writes nothing to it, and one whose memory followed the rename (the ignore moved to the list's end,
  UsernameChange.java:64-70) moves the stored entry to the end rather than adding it twice. `SocialEntriesTest` checks
  both. A list naming the renamed player twice so loads the new name twice, where upstream's save writes the old name
  back once, and a list already naming the new name keeps its two copies in their stored order (D-ignores-by-entry).
- **The account's state** (rank, ban, mute keys) is not the save's: a load puts the account's rank in the row's group
  and its keys in the cache, and a save strips them (D-account-state). An account change (`changeAccount`) runs on the
  world's account lane, which keeps one account's changes in order and waits out an outage: the account row locked,
  the state and the version written with a `staff_actions` row, and `StaffOrder.AccountChanged` posted to every world,
  its own among them, in the transaction (`AccountRows.change`). An attempt asked again after an outage at its commit
  writes nothing when the staff rows hold the version it wrote. A world compares each player's group and mute keys at
  every tick boundary with what it last knew stored and writes a difference so (D-account-state-at-once); a state the
  store answers or another world tells is taken into the play once every change of the play's own is written, the one
  made since the last boundary first, and the latest version applies (`AccountPlay`). An IP's mute lifted on another
  world is written only where the account still holds what this world knew (`KeyMode.SET_IF`). A ban's and a mute's
  end is wall time, stored and read as it is: a live world's wall clock is the host's (`GameClock`, design §2), so every
  world of the deployment, and the tools, read one end alike; in lockstep and with a set clock origin it is the
  recorded clock, so a replay's ends are as recorded. The game clock, which times what elapses within one world, never
  reaches the store or the bus.
- **Bank presets** go with every save of a character on a world with `want_bank_presets`, and are read with it there, as
  upstream's save and load do on MySQL, its live servers' store (GameDatabase.java:895-948, PlayerService.java:312-330,
  MySqlGameDatabase.java:746-788, :1722-1746): a row per filled slot in `character_presets`, dirty-tracked as the items
  are. A world without them loads none and its saves leave the stored ones as they are (the row's `presets` null, as its
  iron man row is), so a realm's conf turning them off loses none. A load keeps an amount only for a stack or a note,
  else 1, and leaves an item with no definition out (BankPreset.java:52-95). Upstream on SQLite, the reference's store,
  saves them but reads none back (`docs/upstream-bugs.md` U121), so every recording's SAVED digests hold empty presets,
  and fastrsc's SAVED digests them empty too (`docs/engine-skeleton.md`, SAVED); a preset is compared only within a
  session. Checked by `StoreTest`, `SaveRoundTripTest` and `server`'s `BankPresetsLiveTest` (a preset saved in the bank
  is there at the next login; a world without presets keeps it stored).
- **Logins** have a lane and a connection of their own, so no save waits ahead of a login nor takes its connection. A
  login's read (`loadForLogin`) is one statement: the account, its password, ban and state, its session, its
  character's row, bank, presets and socials. Its claim is one more, which locks the session, tests the holder's
  liveness, takes the next epoch and sets it as the holder of the account's character here (0 elsewhere), returning the
  account's state and the character's save sequence; it reads the character again only when the session the read saw
  was held or has moved since, or the save sequence has.
- **Registration** makes the account, its free session, its character in this realm and its character in every other
  realm with a new character (`newCharacters`) in one transaction, refused
  with `NameTaken` when the name or its hash is held anywhere in the deployment. `registeredSince` counts the whole
  deployment's registrations from the IP.
- **Every account has a character in every realm.** A store with `RealmDefaults` (the realm's conf's registration:
  the players table's tile, every skill at its minimum) writes them to its realm's row at boot (`realms.new_*`, V14) and,
  in the same transaction, makes that character for every account without one here, as a registration would have:
  created when the account was, from its creation IP, `lastLogin` 0 so its first login opens the appearance screen and
  gives the starter items. An account made anywhere afterwards (registration, the website, the tools, an import) is made
  with its character in every realm that has a row (`PgCharacterStore.newCharacters`), and each realm's worlds are told
  by a `CharacterMade`. `load` of an account with no character here (a store without defaults) loads nothing.
- **`accounts()`** lists every account of the deployment with its rank.
- **The auction house** is per realm, and every world of the realm serves it (`docs/auction-house.md`). Each world
  holds the realm's rows on its game thread (`AuctionTables`), from its boot's `loadAuctions`, its own answers and the
  bus. Each operation (`auction`) is one transaction on its character's lane after the character's earlier writes: the
  character as the operation leaves it, its mark (`auction_marks`), and the listing or claim rows it reads under their
  locks and decides on (`AuctionOps`), refused with those rows when they are not as the asking world read them; the
  rows it wrote go on the bus in the same transaction. A lost answer is told landed or not from the mark, read under
  the character's row lock (`auctionLanded`).

## Staff tools

- **The staff index.** As it boots a world loads `staffIndex()`: an entry per account of the deployment with a
  character, its fields this realm's character's, else its most recent one's (`docs/account-changes.md` §4.8): name,
  rank, ban (-1 for good), last and creation IPs, login date, skill total and its `mute_expires` and `global_mute`. The
  world keeps it on its game thread (`StaffIndex`): a character made or logging in, each save and each rename update it,
  and its staff commands write it before the store; an account change another world or a tool made updates it at the
  boundary for an account not online here, and the world's own online players' entries follow their saves, as
  upstream's database view of them does. Content's `GameDatabase` reads it, so no staff lookup waits for the store
  (content-port.md §7.1).
- **The staff writes.** A mute key (`insertCache`, an upsert that keeps a key's type; `updateCache`, the type kept),
  `clearMutesByLoginIp`, `ban` and `banAll` are account changes on the account lane, each one transaction with its
  `staff_actions` row and the notice every world takes; `banAll`'s and `ban`'s kick goes to the world holding the
  session, which unregisters its player only if the session's epoch is still the kick's. `copyPassword` (the target
  named as stored, upstream's `username = ?`) is an account change of the target's password and legacy salt.
  `moveCharacter`, `removeItem` and `setItemAmount` write a character no world holds (D-stored-writes-held): each locks
  the character's session, is refused with `SessionHeld` while any world holds it, and moves the epoch on when it
  writes; an item by its slot and the item loaded there, changed only while the slot still holds it (U177), the place it
  left kept empty until the next save packs it. A
  rename's rows are `AccountRows`', which the account tools write too (Accounts and the admin API).
- **One path for an account command** (`docs/account-changes.md` §4.9; content-api's `Elsewhere`). A command branches
  on what its world sees: its own players, then the presence the other worlds replicate (`GameWorld.onlineElsewhere`,
  false on a world on its own). A target here takes upstream's online path and an offline one its offline path, with
  upstream's bytes at upstream's tick. A target online on another world, of any realm, takes the online path there (a
  deliberate deviation, D-account-target-elsewhere):
  - The change goes to the store as an account change with the command's part (`CharacterStore.Command`): the
    issuer's group, which upstream's limits and U165 test on the target's stored rank inside the transaction, and the
    lines the target is told. The staff member's lines come once it commits; refused on the rank, upstream's refusal
    line; the target no longer held anywhere (`NOT_HELD`, gone since the view), the command's not-online line.
  - The notification carries the target's lines and a kick, a `::kick`'s with upstream's forced unregister a second
    later (Moderator.java:1057-1068). Only the world holding the session at the change's epoch tells them and logs the
    player out, so a hop between the view and the change tells no one twice. A name typed with an underscore is read as
    its hash reads it, a space.
  - `::setgroup` and `::kick`, which upstream has only for a player online, so reach players on every world and
    realm; `::ban`, the mutes and `::rename` take their online path; `::copypassword` refuses such a player as online;
    `::muteall` treats each linked account by where it is, with no rank test but its loop's, as upstream's.
  - The database out of reach (decision 5): the change waits on the account lane until it is reached, or until the
    store closes (What an outage still costs, below), and the staff member is told once that it waits, before the reply
    (`SqlLane.change`).
- **A rename of a player online anywhere** waits for its logout on the world holding it, as upstream's waits on its own
  (Moderator.java:603-618), and is never made under a player in play. The store (`CharacterStore.rename`, with its
  `Renaming` and its `Renamed` answer) makes it only while no world holds the session, or for the holder's own player
  logging out under the epoch it held; held otherwise, by another world or by this one's claim or player, it is parked
  with the holder (`StaffOrder.RenameParked`: the rename, the holder's world and epoch, the target's lines), or, for
  upstream's offline path, not made, as upstream's makes nothing of a player online (UsernameChange.java:37-41).
  - The holder tells the player the lines and runs it after the player's final save commits (`usernameChangePending`),
    the logout going on whatever becomes of it. A claim not yet joined keeps it until the join. A session that moved
    on since, the player gone, relogged or hopped, has it asked again, parked where the session is now or made.
  - Nothing is made for an account that no longer has the old name, so a rename asked twice is made once, nor onto a
    name another account took meanwhile; nothing is parked with a world that is down or stale, and staff is told that
    world is not answering. An outage is waited out, staff told once.
  - The staff member gets upstream's online line once it is parked. Players listing the account follow in memory on
    every world, as upstream's world updates its own (UsernameChange.java:46-73): the world that made the rename once it
    is made, every other at the notification's boundary; their saves write friends and ignores by entry, so none puts
    the old name back.
- **Writes to a stored character** of a player the world does not hold, `::teleport`'s tile and the removals of
  `::ritem`, `::rbitem`, `::wipeinventory` and `::wipebank` (`docs/account-changes.md` §4.10; content-api's
  `StoredWrites`), are refused while any world holds the character (D-stored-writes-held). A target the view shows
  online elsewhere gets the command's not-found line at once and nothing is written; a login inside the view's
  boundary is caught by the store's session lock, and the line comes at the refusal. So is a login on this world
  between its claim and its player's join, on a world on its own too, where upstream writes a row its login has read
  and its player's save writes over.

## The game logs

Upstream's logger thread (MySqlGameLogger.java) as `GameLogWriter`: a queue of 100,000 rows whose `add` never throws or
waits (upstream's throws into the game when its 10,000 fill, U23), drained once a second by a virtual thread (upstream's
every 50 ms) in batches of up to 1,000, one transaction each (`GameLogs`). The queue also holds at most 64 MiB, a row
counted at two bytes a character of its strings: a flood of the longest chat lines stops there. A full queue drops the
row and counts it in the log, and the next batch after drops carries one `generic_logs` row of how many rows and bytes
went; a batch the store refuses is tried again, backing off to 30 s, until the store takes it or the world stops,
which waits up to 10 s for the rest. Times are the wall clock's seconds, as upstream stamps a query as it is made
(Query.java:10-13). The rows: public chat (a muted player's as "(MUTED) …", ChatHandler.java:76-84), private
messages delivered or refused to a player online anywhere (GameStateUpdater.java:1349-1350) and global chat's
`Global$` lines (World.java:1087-1088), trades (TradeLog.java), staff actions (`StaffLog`), the shops', pickups',
telegrabs', drops' and sleep words' lines (`generic_logs`), the live feed (levels near and at the limit, PKs, a
hardcore iron man's death, quests, minigames, valuable drops), each item an NPC's death rolls, the KBD's rare table's
too (`droplogs`: the loot owner, the item, the amount, the NPC's id; Npc.java:523-532, :600-607, :619-626), and abuse
reports (`game_reports`, with the reported
player's lines of the last minute, GameReport.java:39-50). Each row carries the characters it is by and about where the
engine knows them (the player's `databaseId`; a typed name's only while a player of that name is online here).

| Kind | Table | Transaction |
|---|---|---|
| chat, private messages, trades, generic lines, the live feed, drops | `game_log_chunks`, read as `game_log`: wall second, world, kind, `actor` and `target` (character ids), message, `detail` (a trade's items and IPs; a drop's item, amount and NPC; a name no character stands for, as `Global$`), a row a kind and UTC day of the batch holding its lines' columns as arrays in the batch's order (docs/schema.md §2.2) | one multi-row insert a batch on the game logs' own connection, not waiting for the flush (docs/schema.md §5, decision 5) |
| staff actions | `staff_actions`: the issuer's name, the affected player's account, `staff_log <action>`, and upstream's columns with both characters' ids and the wall second in `detail` | durable: a batch holding one waits for the flush |
| abuse reports | `abuse_reports`: both characters' ids and the names as typed, upstream's columns, which is where staff read them | likewise |

No row is refused for what it holds (docs/schema.md §2.1, rule 5): a NUL character, which Postgres's text and jsonb
cannot hold, is written as U+FFFD, and a value of another type than its column's as its text or NULL. `game_logs`
names the kinds kept (`chat`, `private_messages`, `trades`, `staff`, `generic`, `live_feed`, `drops`, `reports`; `all`
by default, or `none`); a row of another kind is dropped as it is added.

**Partitions.** `game_log_chunks` is partitioned by UTC day of wall time, `staff_actions` and `handovers` by UTC month of the
database's clock (`Partitions`). A live world's heartbeat starts a pass at its first beat, every hundredth, when the wall
clock's day changes and as its store boots with the wall clock, on a thread of its own under an advisory lock (one world's pass
at a time; another world finding it held skips): today's and tomorrow's day and this month's and next month's made,
each closed day packed again into chunks of up to 1,000 lines a world and kind and given its GINs on the chunks' actors
and targets, in one transaction, so a day with its index on actors is one already packed. The day being written has its
BRIN and GINs of its own on actors and targets (`_open_actor`, `_open_target`, with `fastupdate`), made with the day and
dropped when it is packed, so a staff read of a character's lines today reads its chunks and not the whole day
(docs/schema.md §3.5). With
`game_log_retention_days` each day whose every line is older dropped whole. Each table's default partition takes a
row no partition covers, so a write never waits for a pass; a partition whose range the default holds rows of cannot be
made, which the pass logs as an ALERT and passes over. `StaffRowsTest` checks every kind, a 2,501-row run, a kind left
out, a store that refuses, rows no column type refuses and the drain a second; `PartitionsTest` the upkeep.

## Sessions

One session per account across the deployment: a `sessions` row with the account, the holding world and instance,
and an epoch that only grows. The claim that takes an epoch sets it as the `holder` of the account's character in the
claiming realm (0 on its others), and each save of the character writes its row only where `holder` is that epoch and
`save_seq` the one its image holds (`docs/schema.md` §2.3), so the check costs the save no other row.

| Step | What happens |
|---|---|
| Claim (`claim`), after the password checks | The session row locked; refused (empty) while another instance holds it, up with a fresh heartbeat. Another instance up with a stale heartbeat, not yet reaped, is reaped first (Heartbeat and expiry, below), then the claim taken. A session this instance holds is refused as well while the store holds the character (below), and taken back when it does not. Else the epoch goes up by one, the session names this world's instance, and the account's characters take the epoch as their holder in this realm, 0 in the others, in the same statement. The login goes on with the character as it stood when the claim took hold: its read's, when the session was free then, its epoch has not moved since and the character's save sequence is the read's, else read again once the claim holds it; the account's state read after the claim, so a ban whose kick held the session while the claim waited is refused as the read's ban is, and a kick of the claimed session before its player joins unregisters it at its join. Refused with `Fenced` when this world's own instance is down |
| Save (`save`, `saveMaxSkill`, `stampLogin`, `saveCache`) | The character's row updated where `holder` is the epoch this world claimed and `save_seq` the image's, the sequence moved on. A row the update misses is read under its lock: a holder moved means another world took a later epoch, and its writes are refused with `SessionLost` (`server.persist`), writing nothing of it; a sequence moved means the stored row is not the image, which is read again by the character's id (a rename on the account lane does not move it) and written against in the same transaction. The update's row lock holds to the commit, so no claim slips in between |
| Final save (`saveAndRelease`) | The save with the holder set to 0, the session kept; once its commit is answered, the release in a transaction of its own that waits for the log (the session freed where its epoch, world and instance match). A hop's new world answers "already logged in" until the release commits. A release that fails leaves its account doubtful, its session released at the next beat (below); the save stands |
| Release (`release`) | A claim that never joined, freed without a save, its characters' holder 0; one that fails leaves its account doubtful, its session released at the next beat (below) |

**Heartbeat and expiry.** The heartbeat is the world instance's (`worlds.heartbeat`), one row per world rather than one
per session: a session lives while its holder's instance is up with a heartbeat younger than the deployment's expiry.
`WorldNode.heartbeat()` refreshes its own, without waiting for the log's flush, and reaps every instance whose heartbeat
is stale: marked down, its sessions freed and their characters' holder 0, and every world told on the bus. Its
characters stay as they were last saved, as upstream's do after a crash. A live heartbeat reaps only once its own world
has beaten on time for an expiry (Outages, below). The expiry is at least three heartbeat intervals, refused at boot
otherwise (`DeploymentConfig.EXPIRY_BEATS`): a world back from an outage beats within an interval of the database
answering, inside the grace of one expiry the first world back gives it, and a world that is merely slow misses two
beats in a row before anyone may reap it.

**A claim reaps a stale holder.** A claim that finds the session held by another instance, still up but with a heartbeat
older than the expiry, reaps that instance first, as a heartbeat would and in a transaction of its own
(`Deployment.reapStale`), then claims. Taking the one session alone would leave the holder free to save every other
character it holds, so a group of its saves with one member's session taken would commit the rest (D-joint-saves). Once
it is reaped, every save from it is refused. The test is the one a claim already made to call a session held, against
the same expiry, so a reap comes no sooner than the session became claimable. A world that is merely slow does not cross
it: its heartbeat beats on a platform thread and a connection of its own, every 5 s against an expiry of 30 s
(`deploy/authentic.properties:17-18`), every 2 s against 30 s in the tests, so it has to miss six beats in a row,
fifteen in the tests. A world within its own grace (after its boot or an outage) refuses such a claim instead of
reaping. A holder that beat again, or that another world reaped meanwhile, is left as it is, and the claim is tried
again.

**Fencing.** A heartbeat that finds its own instance down (reaped while it could not reach the database, or replaced by a
newer boot of its number) sets `fenced()`; every later save is refused by the epoch check and every bus write by the
instance check. The world must then stop without saving anyone.

**Registration of a world** is refused while the number is up with a fresh heartbeat (`WorldRunning`), unless
`takeOver`, which reaps the instance it replaces. A clean `WorldNode.close()` marks the instance down at once.

**Lock order** everywhere: `worlds`, then `sessions`, then `characters`, then an auction house operation's rows (its
mark, the listing or the claims, then `auction_book`), then the bus. An
account change locks the session (a kick's, shared) before the account row. Transactions retry on a
deadlock or serialization failure.

Checked by `SessionsTest` (two worlds in one JVM), `TwoJvmTest` (two worlds in two JVMs), `ClaimRaceTest` (claims of
one identity let go at once, five rounds each: six threads on one world; two on each of three worlds in one JVM; the
parent's world and two child JVMs' at one wall-clock millisecond. Exactly one is granted per round, and the session's
epoch, which counts grants, equals the round) and `PartitionTest` (a world behind a TCP proxy that is cut: its save fails
while partitioned; once its heartbeat is stale the other world reaps it and takes the session; after the partition heals
its save is refused with `SessionLost`, its heartbeat finds it fenced, its bus write is refused, and the character is
what the new holder saved. A world up but stale with two characters: a claim of one on another world reaps it, and its
group save of the two then commits neither. A claim of a session whose holder beats on time is refused and reaps
nothing).

**A second login is refused, on this world or any other** (design §2, deliberate deviations). Upstream checks "already
logged in" against its own world list only (LoginRequest.java:244), so two logins of one name answered in one login
pass are both answered as successes and the second is dropped at its join (World.java:672-673), after its load has
started its events under the shared username hash; with a poisoned save its death duplicates the inventory. Here the
login lane refuses a login of an account with a login validated and not yet joined, or already joined, with
`ACCOUNT_LOGGEDIN` (4) at upstream's position (`Logins`' pending joins beside the world list), and nothing is loaded,
answered as a success or started for it. The store's claim refuses too while a claim of the identity is held:
`PgCharacterStore` refuses a session held by any instance that is up, its own included while it holds the character,
on a world on its own as on a deployment's. The reference keeps upstream's behaviour, and no corpus file holds this race.

**A claim whose answer was lost is taken back.** A claim's commit can land while its answer is lost (the connection cut
at the commit): the login is answered 0 (`LoginRequest.java:281-284`) and nothing is loaded, but the session names this
instance. The next login of the account here finds the session this instance's with no entry for the character in the
store's held map, and takes it back: the epoch moved on, the character read under the new claim. A release that failed
leaves the same, and its entry goes with it. The map gains entries only on the login lane, from a claim, and loses one
only once a final save has committed (before its release), its session is lost, or the world lets go a claim that never joined, so
a logout still being written keeps its entry and its session is refused; the world's list has refused that login before
it reaches the store.

**A final save keeps its session until it is answered.** The player leaves the world at the pass that takes its final
row, the boundary where the reference removes it (docs/item-integrity.md §15): from then nothing of it runs, shows or
changes, and every try of its final save writes that row. Until the commit is answered the world still holds its
session: the account is refused a login here (its fence, `Fence`) and the store holds the character. Were the session
freed in the final save's transaction, a commit landed with its answer lost (the connection cut at the commit) would
leave the session free while the world, told only that the database is out of reach, means to write the row again:
another world's claim could take it and go on with what that commit stored, and this world's later write would then
be refused at best. So the final save clears the character's holder, which no save of this world's writes past, and
keeps the session; only once its commit is answered is the session released. A claim meanwhile finds the session held by an instance that is up and beating, and is
refused, as a hop is until the release; one that finds that instance stale reaps it first, so the world writes nothing
more. The world asks a final save that met the database out of reach again: if its earlier commit landed, it finds
the session still this world's at the epoch it claimed and the character as that commit left it (its holder cleared,
its save sequence the one that commit would have left), reads it again under the row locks and writes what changed
since against it, as any save whose commit went unanswered is, then releases the session, and the player leaves saved.
A world reaped meanwhile finds the session no longer its own: the save is refused as its session lost and writes
nothing, the character as the landed commit left it. Checked by `SessionsTest` (the save asked again written, its
session kept from another world's claim until then, and nothing written once its world was reaped) and
`LostAnswerLogoutTest` (a world in a JVM of its own, its link cut while the final save's commit is held at its end:
the save asked again is answered committed, and the audit log's `check` finds every span explained across the next
login).

**The world's side of a session** (docs/item-integrity.md §15.4). The world fences every account it holds from the
login's answer to its release (`Fence`): a login of a fenced account is refused 4 here, as the store refuses its claim
elsewhere. A loaded character is plain data until its admission, which validates every read that can throw on the
character's data before it publishes the player to every structure of the world in one step (`GameServer.join`,
`publish`); a throw in the validation publishes nothing and lets the claim go unsaved (`release`). Its departure, at
its logout's pass, takes the final row and takes the player out of every structure in one step (`GameServer.depart`).
The fence owns the final save: every try writes that row, a store call that throws outright being one more try, and it
releases the account only once the store answers the save committed or refuses it as its session lost. Under the test
capability every tick's end checks that every structure agrees on who is in the world.

**A lost claim's session is released at the next beat.** A claim or a release whose call failed leaves its account in
the store's doubtful set. After each heartbeat that reaches the database, the login lane, serial with the claims, takes
the doubtful accounts' sessions that still name this world's instance under their row locks, in one transaction, and
releases each whose character the store does not hold, clearing the characters' holder where it is the epoch the lock
read; the epoch stays, as a final save's release leaves it. Each release logs one line. Every name looked at leaves the
set: one released, one claimed here again first (its player's), and one another world or none holds. While the database
is out of reach no beat reaches it, so nothing is tried; a settling it fails is tried at the next beat. Until the
release, other worlds are refused the session, a staff edit of its stored items is refused, and an operator's rename is
parked with this world, which asks the store again: one the store parks straight back at the epoch the world asked
about, which nothing there holds, waits five seconds of game time before it is asked again, and once the session is
free the store makes it. The release comes within a heartbeat of the database answering again (`heartbeat_seconds`, 5
by default), a take-back as soon as the account logs in here.

Checked by `server`'s `ClaimTest` and `DuplicateLoginTest` (a world on its own, live over sockets), `SessionsTest` and
`ClaimRaceTest` (the store), and `EngineOnBackboneTest` (the engine on Postgres: one world, two worlds in one JVM, two
JVMs; below).

## Messaging

`Endpoint` is one world's place on the bus. Posts keep their order; deliveries come in the bus's order, the same for
every world; the game thread posts and takes what has arrived at its tick boundary, and nothing blocks it.

**`PgBus`: an outbox table, `NOTIFY` as a doorbell.**
- A write bumps `bus_head.last_id` by its batch in its transaction. The row lock serializes writers to their commit, so
  ids commit in id order: a reader that has seen id n has seen everything below it, and reading from the last position
  never skips a late commit.
- Each write first checks the sender's instance is up, under the lock of its `worlds` row, the row the reaper locks to
  mark it down: a world-down comes after everything its instance wrote, and nothing it writes after. The writer numbers
  its batches, and each batch's transaction sets `bus_batch` to its number there: a batch asked again after its
  commit's answer was lost (the connection cut at the commit, which `Database.transaction` does not retry) finds its
  number when it landed, and is not written twice, so a private message, a global chat line or a notice arrives once
  (`BusTest.a_batch_whose_commit_answer_was_lost_arrives_once`).
- The writer sends `NOTIFY fastrsc_bus` in the same transaction. A reader on its own connection `LISTEN`s and reads by
  id from its position, and on a lost connection reconnects and reads on from its position: only doorbells are lost
  (`BusTest.a_live_reader_resumes_after_its_connection_is_cut` cuts it three times).
- A world applies what arrived only at its tick boundaries, so a live reader reads once a tick: shortly (30 ms) before
  the boundary it expects from the game thread's last two, once a doorbell rang or its poll ran out since its last read;
  until it has seen two boundaries, on each ring or poll (`BusTest.a_live_reader_reads_once_a_tick`). A read is one
  statement, prepared once per connection, the head's prune mark joined to the batch. A stepped endpoint's catch-up reads
  everything there is, as before. Live, a message committed within about 30 ms of a boundary applies at the next one.
- A message can be keyed (presence): `bus_state` keeps the latest per (kind, key), a later epoch replacing an earlier
  one and a retire removing it. A world that joins reads the kept state and the head in one snapshot and follows from
  there.
- A world's heartbeat prunes messages older than the deployment's retention every hundred beats. A reader behind the
  pruning starts over from a snapshot (`Resync`), then reads on from the oldest message left.
- The store writes its account messages inside its own transactions (`postWithin`): an account is on the bus exactly
  when it commits.
- What no world sends goes on the bus from world 0 (`Bus.announceWithin`, `announce`), to every world in the bus's order
  among the worlds' own: the importer's identities (below), inside the import's transaction, so a rolled-back import
  never arrives (`BusTest.a_message_from_no_world_reaches_every_world`).

**`MemoryBus`** is the same contract in memory, for worlds in one JVM. An announcement there is appended after its
sender's commit.

**Failures off the game thread** (`Outage`): the bus's writer and reader, the clan writer and the heartbeat tell the
database out of reach (a lost connection, SQL state class 08 or none, class 53, 57P01 to 57P03, a shutdown or not yet
taking connections, or 57P05, an idle session timed out) from every other failure; a dropped database, 57P04, is one
of those. An
outage is waited out and logged as it starts, once a minute while it lasts and as it ends. Any other failure would only
repeat: the bus's writer drops the batch, logging what it held (`BusTest.a_live_writer_drops_a_batch_the_database_refuses_and_writes_on`);
the reader, which has nothing to give up, logs it and reads again; the heartbeat logs each failed beat and beats again;
the clan writer settles the op (below). The lines go to the world's log (`Backbone.log`, which `GameServer` gives the
world's), and to standard error before it has one. Stepped, an outage is the host's, thrown from its flush or catch-up.

**Addressing.** A message goes to one world, to every other world (`EVERY_WORLD`), or to every world with its sender
(`ALL_WORLDS`), which reads its own back in the bus's order among the others' (the clans, below). `Endpoint.mode()` says
whether the endpoint is live or stepped.

**Modes.** Live, writes and reads run in the background. Stepped (lockstep), nothing moves until the host calls
`flush` and `catchUp`: every step is every world's tick boundary, then every world's tick, then every world's flush,
then every world's catch-up. What a world sends in a tick then applies everywhere at the next boundary, on every run and
on either transport (`CrossWorldTest.deterministic_on_either_transport`: Postgres twice and memory once, the same log).

## Outages

An outage of Postgres itself (a restart, a crash, a stall, the connections exhausted) reaches every world at once. Each
rides it out and resumes where it was: its sessions held, its heartbeat beating, its bus reader at its position, its
saves written once the database answers. The game threads never wait on the database, so the worlds tick and their
players play throughout; what needs the database (a login, a claim) is refused until it is back.

| Part | During the outage | After |
|---|---|---|
| Heartbeat (`WorldNode`) | Each beat fails, logged once as the outage starts and once a minute (`Outage`); the instance stays up | The first beat that goes through after one came late (more than one and a half intervals since the last) logs `beat again after N s` and reaps nobody for the next expiry. A world's boot starts the same grace. The heartbeat's connection is its own, outside the pool, opened again at the first beat after the server ended it, so each world's first beat back comes within a beat of the database answering: a pool hands out nothing until its refill gets a connection, which HikariCP tries with a backoff of up to 5 s, out of step with every other world's pool |
| Reaping | Nobody can write `worlds`, so nobody is reaped | An instance is reaped once a world that has beaten on time for an expiry finds its heartbeat stale: a world that died with the outage is reaped an expiry after the others came back |
| Saves (`Logins.saved`) | A save that fails with the database out of reach (`persist.Unreachable`: SQL state class 08 or none, 53, 57P01 to 57P03, 57P05) waits; `saving` stays set, so no other is queued for the player; logged once, as `the database is out of reach: saves wait for it`, and once a minute | Asked again from the first pass two seconds (game time) after its failure, writing the player as that pass takes it; a logout's final save is still a `saveAndRelease` of the row the player left the world with at its logout's pass, so its session is freed only when it commits. `the database answers again` is logged when they are written |
| Bus (`PgBus`) | The writer keeps its batch and waits; the reader reconnects with a backoff | The batch is written once, unless its number shows it landed; the reader reads on from its position, so nothing posted during the outage is lost |
| Clans (`SharedClans`) | The writer waits, the ops queued | Written in order, each once: an item whose number is on the world's row landed |
| Sessions | Untouched | As they were: every save checks the same epoch |

**Why every world resumes.** After an outage longer than the expiry every instance's heartbeat is stale at once. A
reaper that judged on its first beat back would mark every other world down, and each would then find itself fenced and
stop without saving. A world back from an outage cannot tell whether it alone was cut off or the database was out for
everyone, so it reaps nobody until it has beaten on time for an expiry; every world back from the same outage beats
within that time and is never judged stale. A booting world waits the same expiry before it reaps, so a JVM started just
after an outage judges nobody before the others are back either. A world that beats only when its host asks (a stepped
host, the tests' lockstep) has no interval, so no grace: it reaps on every beat.

**The anti-dupe guarantees hold** (design §8). The grace only ever delays a reap; it never keeps an instance up that
another world marked down, and nothing it changes lets a world write without its session. A world cut off alone (a
partition, a stalled JVM) is reaped by the others, whose beats never stopped, once its heartbeat is stale; when it comes
back its saves are refused by the epoch check (`SessionLost`), its bus writes by the instance check, and its heartbeat
finds it fenced, exactly as before (`PartitionTest`). A save that waited out an outage is written under the epoch it
held: if the world was reaped meanwhile, it is refused.

**What an outage still costs.** A login or registration during it is refused, as a store failure is. A world stopped
during an outage cannot write its final saves: they fail and are logged, as at any stop that cannot reach the database.
An account change or a rename still waiting on the account lane gives up at its next attempt once the store closes,
with an `ALERT` line naming it, so the stop and the JVM's other worlds' stops are not held up: it is made only if an
attempt of it landed with its answer lost (`AccountStateTest`). A JVM that dies during an outage loses what its players
did since their last save, as any crash does. For a planned
Postgres stop longer than a few minutes, stop the realms first (`docs/deploy.md`).

Checked by `OutageResumeTest` (three JVMs' deployments, live heartbeats of half a second and an expiry of three seconds,
on a Postgres of the test's own that it stops for nine seconds and starts again: the two worlds that come back are
neither reaped nor fenced, their claims and epochs unchanged, a save that met the outage failing as out of reach, a bus
message posted during it delivered after; the third, whose database was closed with the outage, is reaped an expiry
after the first beat back and its player's session freed. The same test fails on the earlier heartbeat, which reaps and
fences a returning world; a world's heartbeat also beats on while its pool's connections are all taken, unreaped by
another past its grace) and `OutageEngineTest` (two Uranium worlds in one JVM with players on both, Postgres stopped for
twelve seconds, an expiry of four: a player walks and another walks and logs out during the outage, its connection
closed at once; after it, the logout's final save and its release commit, the walker's autosave lands, neither world is
fenced or reaped, and a private message crosses the worlds).

## Socials across worlds

`SharedBackbone implements Backbone`, one per world, game thread only.

- **`account` and `online` answer at once, from memory**, as upstream reads its database and its world list in the same
  tick (FriendHandler.java:40, :65). The account index holds every identity of the deployment, loaded at boot and
  followed by account messages; a world's own registrations and saves reach it through `put`, as `LocalBackbone`'s do.
  `online` reads this world's own players first, then the presence other worlds replicate.
- **Presence.** Each player's `Peer` (privacy, friends, ignores, rank, icon, index) goes on the bus as a keyed message
  carrying the session's epoch, its world's number, instance and name. Before a notice about a player leaves, that
  player's presence goes, so the world that applies the notice reads the player as it was when the notice was made. At
  each tick boundary (and in lockstep at each flush) every player whose socials changed without a notice (a friend added
  that nobody was told of) sends it again. The engine marks each change to what a presence carries
  (`GameWorld.socialsChanged`: a friend or an ignore added or removed, a rename moving other players' entries, a privacy
  setting, a group set by `::testreset` or a staff command, an icon chosen with `::set_icon`) and the store each session epoch it puts or removes
  (`PgCharacterStore.onEpochMoved`), so the boundary refreshes only those players, in world-list order; while more
  presences stand sent than players are here, it compares every player and retires the rest in hash order, as a world
  that marks nothing always does. Under the test capability each boundary then checks that a comparison of every player
  would send nothing more (`Backbone.checkMarks`). The epoch decides between two worlds' presence for one player: after a
  hop, the old world's late retire cannot remove the new world's. A player still here whose session the store no
  longer holds, its final save committed before the answer reached the game thread, keeps the epoch its presence was
  sent with: a boundary between sends nothing for it, and its logout's retire, at that epoch, takes its presence off
  every other world and off the state a world that boots later reads.
- **Notices** apply to this world's players at once, upstream's timing, and to other worlds' players at their next tick
  boundary, in the bus's order. A `send` goes only to the world the player's presence names.
- **What upstream does only within one world.** A block-private change spares the player at the changer's index
  (PlayerSettings.java:57-63); on another world no player is that one, so the index arrives as -1.
- **A world that goes down** takes its players' presence with it, and each reads as logged out on every other world, in
  hash order.
- **The world a friend is on.** `Peer.world()` names another world's number and name; null on the reader's own world.
  `SimWorld` (tests) shows the rule the engine is to follow: a friend here is online and here (upstream's status 6) with
  this world's name; a friend elsewhere is online there (4) with that world's number, which every client is shown, and
  its name, which the custom client is.
- **The private message count** is the world's own, as upstream's is the server's: a 235 client is sent its 24 bits
  beside the world's number (Payload235Generator.java:523-531), which together tell messages apart across the deployment.

Checked by `CrossWorldTest` (three worlds in lockstep, two realms: friends on other worlds by number and name, private
messages both ways, a block-all and its lifting, a hop refused until the final save commits, the same identity refused on
a third world, a crash reaped and its players gone, the identity free again) and `TwoJvmTest` (the same across two JVMs).

## Global chat and clans across worlds

Design §8: global chat reaches every world of every realm, and clans are the deployment's, their members identities.

**Global chat.** A line a player sends to `Global$` (`GlobalChat.add`, which content's `::g` calls too) is queued
for its own world's global-message phase, upstream's, and goes to every other world as a `Notice.GlobalMessage` on its
`Channel` (`Backbone.elsewhere`, a `NOTICE_ALL` on the bus; one world's backbone reaches none). A world with
`want_global_friend` queues it at its next tick boundary, ahead of what that tick's packets queue, and its phase shows it
as its own line (World.java:1081-1112, FriendHandler.java:177-185): the sender stands in by name, hash, group and the
icon it chose (`::set_icon`), which is all the phase reads of a sender, under the receiving world's block rules, private
message count and rank display. A world without the global friend neither sends nor shows one. A sender that has hopped
to the receiving world is not shown its own line again. `Channel` has one value, `GLOBAL`; a realm's or a world's chat would be another.

**Clans.** `server.social` holds what a world needs of them, with no player references: `ClanState` (upstream's
`ClanManager` and `Clan` as data: names, tags, members in order with ranks, the three settings, at most 200 members),
`ClanOp` (`Create`, `Join`, `Leave`, `Rank`, `Settings`, `Chat`), each checked and applied by `ClanState`'s rules, and
`ClanBook`, the clans a world's players see, with its `Listener`. `LocalClanBook` is a world's own, in memory, for a
world on its own; `SharedClans` the deployment's. `server.player.Clans` is the game side: 199's option 11
(InterfaceOptionHandler.java:356-504), the GUI, list and settings frames, invitations with their 60-second time-out
(ClanInvite.java:87), the attach at `registerPlayer` and the unattach after the logout's save, the appearance's clan tag
(GameStateUpdater.java:1010-1016), and the methods content's clan commands call through content-api's `Clan`,
`ClanInvite`, `ClanManager` and `ClanPlayer`.

| Step | What happens |
|---|---|
| An op on a clan world | Applied at once to what this world's players see, as upstream's are, and queued to be written. A clan made here is known here by a negative id until the record numbers it |
| The record (`ClanStore.apply`) | In one transaction: this world's instance checked up and the item's number, this world's next, set as its `clan_item` (an op or a note asked again after its commit's answer was lost finds its number there, and is not applied twice: `ClanBookTest.a_clan_op_whose_commit_answer_was_lost_is_applied_once`), `clan_book` locked, every clan read, the op checked and applied by the same rules every world applies it by, the clan written back with its version one higher, and the op with the verdict, the clan's id and its version on the bus to `ALL_WORLDS`. The record is always the clans at the bus's head. Writes keep the order made: live on one virtual thread per world, waiting out an outage until fenced; stepped, in the host's flush. An op the record fails on for any other reason (a member who is no identity of the deployment) would fail again: it goes on the bus refused, the failure logged once, and the writes after it go on; an invitation or note that fails so is dropped, logged. Only an op whose refusal cannot be written either is given up, logged |
| Every clan world | Applies each op the record took to its confirmed clans in the bus's order, so every world holds the same; another world's op is shown to its players as it applies (`Listener.arrived`) |
| Settling, at each tick boundary | The view is made again from the confirmed clans with this world's ops still on their way after them, under the ids the record gave their clans. Players shown otherwise are put right (`Listener.reconciled`): a pointer, list or settings that differ sent again, a clan no longer held left. An op the record refused (another world's came first) is answered with the refusal upstream's own check gives, from `ClanState.refusal` on the clans the record decided on: a create's box, "There is already a clan with this Clan Name or Clan Tag" or "You are already in a clan" (InterfaceOptionHandler.java:385-403); a rank or settings change's line, "You are not the leader of this clan" or "You are already the leader of the clan" (:455-462, :476-479). A refused join, leave or chat, or an op the record failed on, is passed over without a word, as upstream passes over a full clan or a member gone (Clan.java:28, :55-57, :84-91) |
| A world that boots | Joins the bus first, then loads the record; an op it then reads that its load held is passed over by the clan's version |

**A rank change naming the leader in another case** is refused as one naming the leader in its own case, by the handler
(`Clans`' RANK_PLAYER) and the record (`ClanState.refusal`) alike: upstream's exact test (InterfaceOptionHandler.java:
459-462) lets it through to `updateRankPlayer`, which finds the member ignoring case and demotes the leader without
passing the lead (Clan.java:82-116), a clan with no leader (design §2, deliberate deviations). A clan whose rows already
rank no member leader is refused every rank and settings change by the record, as not the leader's
(`ClanStoreTest`).

**An op reads only the clans it is decided by.** Under `clan_book`'s lock, `ClanStore.apply` reads the clan
the op names and, for a create, every live clan whose name or tag could equal its name or tag and the clan its leader is
in, for a join the clan its joiner is in: what `ClanState.refusal` and `apply` read of the clans. Each is found by a key
(`ClanStore.key`: each code point's upper case, then that one's lower, as `String.equalsIgnoreCase` compares,
StringUTF16.java `compareCodePointCI`), so two names Java finds equal always fold alike; the checks are then
`ClanState`'s own on the clans read, so a fold that joins two names Java tells apart decides nothing. A row with no key
is read by every op until an op writes it. The lock, the order of the writes and the bus's order are the record's above, and every verdict is the one a
read of every clan gives: `ClanStoreScaleTest` fills a clan to its 200 and joins one more, then makes 400 ops at random racing the rules (names in
other cases, the Kelvin sign, dotted capital I and final sigma, which only Java's comparison folds together; gone clans;
leaders already in a clan) and checks each verdict, and the record after, against the same ops decided on the whole
record; and at 10,000 clans each kind of op reads at most ten rows of `clans` and nineteen of `clan_members`
(`pg_stat_xact_user_tables`).

Latency of one op's transaction (`ClanStore.apply` under the record's lock, `ClanStoreScaleTest.latency_*`): an
embedded Postgres with 16 MB of shared buffers on this box, three members a clan, thirty ops of each kind after five to
warm up, milliseconds at the median / the 90th percentile. "Every clan" is the record that read every clan and member
in each op, measured on the same run from a copy of it:

| Op | Every clan: 10 | 1,000 | 10,000 | The op's clans: 10 | 1,000 | 10,000 |
|---|---|---|---|---|---|---|
| create | 0.73 / 1.14 | 3.44 / 5.20 | 26.55 / 33.61 | 1.03 / 1.49 | 1.23 / 1.76 | 0.89 / 1.27 |
| create, name taken | 0.38 / 0.64 | 2.98 / 4.19 | 25.43 / 31.45 | 0.56 / 0.92 | 0.78 / 1.41 | 0.61 / 0.95 |
| join | 1.20 / 1.75 | 3.42 / 4.52 | 25.94 / 34.04 | 1.45 / 1.89 | 0.97 / 1.49 | 0.92 / 1.48 |
| leave | 1.13 / 1.59 | 3.35 / 4.52 | 26.17 / 38.81 | 1.28 / 2.60 | 0.81 / 1.25 | 0.77 / 1.34 |
| rank | 0.47 / 0.81 | 3.22 / 4.41 | 24.96 / 32.46 | 0.46 / 0.87 | 0.68 / 1.07 | 0.63 / 1.03 |
| settings | 1.13 / 1.41 | 3.35 / 4.43 | 27.02 / 33.72 | 1.22 / 1.79 | 0.82 / 1.34 | 0.71 / 1.20 |
| chat | 0.43 / 0.61 | 3.00 / 4.27 | 26.34 / 32.97 | 0.44 / 0.66 | 0.38 / 0.66 | 0.40 / 0.52 |

Reading the op's clans, an op costs about a millisecond at 10,000 clans as at 10; at ten clans the candidate queries
cost a few tenths of one more than reading every clan. The record's lock serializes every clan op of the deployment, so
they go one at a time, about a thousand a second at these latencies.

**Members on other worlds.** A player's presence says whether its world has clans (`want_clans`). A member online on
another clan world is online to its clan; its login there sends the clan's online members, wherever they are, the GUI and
its settings, and its logout the GUI. An invitation to a player on another clan world crosses the bus (`CLAN_INVITE`) and
is made on the invited's world, its time-out there; the inviter's lines from it (the time-out's, a refusal's) come back
as notes (`CLAN_NOTE`) to wherever the inviter is online by name. An invitation to a player on a world without clans is
answered "Player is not online or could not be found!". A member on a world without clans stays a member, sees nothing
of the clan there and shows offline to it.

**An invitation outlives its inviter's logout**, as upstream's, whose logout leaves the inviter's `Player` its clan
(ClanManager.java:95-104): accepted after it, it joins the clan the inviter held at its logout, on its own world or, for
an inviter of another world, once its presence has left the invited's, even after the inviter was kicked from it
offline. A clan gone since, its last member left, is joined by nobody, never the clan the inviter is in since, where
upstream's joins the deleted clan (U186). Its lines are not told to an inviter of another world once it has logged out,
as upstream's go to the logged-out `Player`. An accept on a clan another world has meanwhile deleted is shown at once and
refused by the record, and its settling sends the player the clan's leave.

**A member's icon** on another world's lines (its join's, its clan chat's) is the one that world's rank display gives
its group and the icon it chose with `::set_icon`, which the op carries after the fields an older jar reads, as a global
line carries it (`ChosenIconWireTest`, `ClansAcrossWorldsLiveTest`): what the receiving world shows of a player of its
own, so every viewer on one world sees one icon for a player wherever that player is. A private message carries the
icons its sender's world gave it (Socials across worlds), so two worlds whose rank display differs show its sender
as the sender's world does.

**A world on its own** keeps its clans in its database's clan tables (`LocalClanBook` over `PgClanTables`), written by
upstream's statements for its `clan` and `clan_players` tables (add_clans.sqlite) at upstream's moments: loaded at boot
(World.java:409-411); a create writes the name, tag and leader, so its settings are the table's defaults (kick 1, invite
1, search 2) until the clan is next saved whole (ClanManager.java:159-182); a join, a leave that leaves members and a
passed lead save the clan whole (Clan.java:45-47, :68-75, :94-100); the last leave deletes it, kept as `deleted` so its id
is never given again (upstream's AUTOINCREMENT); another rank is one `UPDATE … LIKE` (ClanManager.java:243-254) as SQLite
runs upstream's, letters matched ignoring case in ASCII only and no escape character; a settings change is written only
by the shutdown's save of every clan (World.java:439-443), so a stop without it loses it, as a crash loses upstream's.
Each write counts one more change in the clan's `version`.

Checked by `ClanBookTest` (two clan worlds in lockstep with no engines: one order on both, a create race refused and
settled, ops made after a racing create renumbered, a third world booting mid-way, the record equal to every world's
clans, the same log on every run and on either transport; a create read back before the op behind it), `server`'s
`ClansTest` (option 11 on one world, and its clans across restarts), `SocialTwoJvmTest` (global chat each way and an
invitation across two JVMs) and `harness`'s `SocialReplayTest` (record and replay, below) and `ClanCommandsTest`
(content's commands).

## The importer

One reader for upstream's schema, `UpstreamSchema`, over SQLite (`sqlite(file)`) or MySQL and MariaDB (`mysql(url,
user, password, db_table_prefix)`): every table it knows, from core.sql and its patches and add-ons; a table or column the
database lacks reads as absent, as on a server that never ran that patch or add-on.

**How it reads**, on either database, as upstream's server reads the same rows (MySqlGameDatabase.java:555-597,
:667-890):
- A NULL number is 0 and a flag is set only by 1, as `getInt` and `== 1` have them: a NULL `x` is 0, a NULL `cameraauto`
  off, a NULL `group_id` 0, the owner's (Group.java:8), which the staff hook then answers. NULL text reads as the column's
  default, since fastrsc's columns hold none. A column the database lacks reads as its patch's default.
- On MySQL, Connector/J's default would read every `TINYINT(1)` as a Boolean, and upstream's flags, combat style and
  cache types are `TINYINT(1)` holding 0 to 3 (core.sql:263-277, :307): the reader turns that off (`tinyInt1isBit`), and
  reads a zero date, which no column of upstream's player tables holds but an operator's might, as NULL.
- A value an `int` cannot hold (an `int(10) UNSIGNED` amount past 2³¹−1, which upstream's own `getInt` refuses too), or
  one that does not parse, makes the account `Unreadable`: refused alone at "read", the import going on. A failure of
  the database itself (a lost connection, a missing grant) is an `SQLException` and stops the import, refusing nobody;
  only a missing table reads as absent.
- Each account is read in one transaction (on MySQL `REPEATABLE READ`), one snapshot of a database its server may still
  be writing.
- A `db_table_prefix` names every table, as MySqlQueries.java:43 does. Upstream itself cannot boot on a prefixed
  database at `273e630b6`: core.sql prefixes nothing, and 2021_03_24_message_logging_length.sql alters `chat_logs`
  unprefixed, so the patch run fails there and the server exits (PatchApplier.java:32-34, Server.java:384-387).
  Upstream's default is no prefix (connections.conf:7).
- An empty `capped_experience` row, which registration makes for every account (GameDatabase.java:360), is not kept
  aside.
- Schemas upstream shipped before `273e630b6`: one from before its 5.0.0 upgrade, whose skills columns are `cur_attack`
  and `exp_attack` (upgrades/2_alter_redundant_columns_5.0.0.sql), is refused whole, as read by name every skill would
  come over at its start; one that never ran 2021_05_27_move_ironman_to_separate_table.sql has its iron man mode read from
  `players`.

| Upstream | Into |
|---|---|
| `players`: username, pass, salt, former_name, creation date and IP | a new row of `accounts` (`PgCharacterStore.insertAccount`, with its free session) |
| `players.group_id` | the account's `rank`, the same in every realm, as the `group` hook answers it |
| `players`: tile, fatigue, combat style, privacy and game settings, appearance, login date and IP, kills, deaths, npc_kills, quest points | the realm's character, one `characters` row (`PgCharacterStore.insertCharacter`) |
| `curstats`, `maxstats`, `experience` | the character's skill arrays, by the realm's column names; a trained skill the realm lacks kept aside, one the source lacks at the realm's start |
| `invitems`, `bank` + `itemstatuses` | the character's inventory arrays in slot order, and its `character_banks` row in slot order |
| `equipped` + `itemstatuses` | the equipment arrays, each item at its wield position (PlayerService.java:267), which the caller's `Realm` supplies |
| `player_cache`, `quests` (in their order), `npckills`, `ironman` | the character's cache by `cache_keys` id, its quests and kill counts in their order, its iron man columns; the account's keys (`CharacterStore.ACCOUNT_KEYS`) left out, below |
| `friends`, `ignores` | the account's `account_friends` and `account_ignores` entries in list order: a friend named twice kept once, at its first place; the ignores as listed, a repeated hash included, as upstream's list keeps one (Social.java:39-42) |
| `former_names` | `account_former_names` |
| `auctions`, `expired_auctions` | the realm's auction house under new ids (`carry`, the default), or the bank (`bank`); the source's rows kept aside |
| `bankpresets` | the character's `character_presets` rows, one a preset that holds anything, in a realm that keeps them (`want_bank_presets`), each row's bytes read as upstream's load reads them (BankPreset.java:52-95), a MySQL server's BLOB or a SQLite server's hex text inside the apostrophes its save adds (U121); a row no load could read whole (a slot past the two, bytes that end early, an item the realm does not define) and every row in a realm without presets kept aside, the report naming them |
| `capped_experience`, `clan_players`, an item's durability other than 0 or 100, a cache value that does not parse | `import_leftovers` |
| `players.salt` | the account's `password_salt`, which every check and hash of its passwords takes (`docs/engine-skeleton.md`, The live path) |
| `player_recovery`, `player_change_recovery` | the account's `account_recovery` rows (pending false, true), the five questions and five answers each a `text[]`, a previous password never set as none |
| `player_contact_details` | `account_contact_details` |
| `recovery_attempts`, `players.lastRecoveryTryId` | `account_recovery_attempts` under new ids, `accounts.last_recovery_try` the last's new id |

Not carried: `player_security_changes`, whose messages hold password hashes (PasswordChangeRequest.java:105-106,
U113), so an imported account starts with no `security_events`; the source's ban and mutes (the rules below);
`players.email`, which upstream writes at
registration (MySqlGameDatabase.java:466-469) and never reads, as fastrsc's registration keeps none; `combat` and `skill_total`, which each save recomputes; `online`. An item's
durability is 100 for every item upstream makes (ItemStatus.java:15, Item.java:66) and 0 for a row an insert made
(core.sql:557), and only upstream's saves read it, so only another value is kept aside.

**Provenance.** Every account handed over leaves an `imports` row: source kind, source server, upstream account id and
name, the export's timestamp in milliseconds (`exported_ms`, or when the database was read), whether it was signed, the
realm (its id; none for a refusal before a realm was known), the outcome, the hook that refused it and why, the source's
ban, mute and offences as the source held them, the account and character it made (`account_id`, `character_id`, and
`account_made`), and the report's warnings as the command line prints them, the kept-aside line included.

**The user's rules** (design §9), fixed in `Importer` rather than asked:

| Rule | How |
|---|---|
| One import per source character, ever | A second import of the same (source server ignoring case, upstream account) is refused at "repeat", whatever name is chosen. The import's transaction takes an advisory lock on the account before it reads the earlier one; `imports_once` (`V1__schema`), unique on `(lower(source_server), source_account)` where `outcome = 'imported'`, holds it against any other writer. A refused import does not count |
| The source's bans, mutes and offences are ignored (D-import-sanctions) | Recorded in the `imports` row and nothing more. A ban and the mutes are the account's (`docs/account-changes.md` §4.1), and the account is made with none: `banned_until_ms` 0 and its cache columns null. The cache's mutes (`mute_expires`, `global_mute`, `shadow_mute`, Player.java:1351-1374), the account's keys (`CharacterStore.ACCOUNT_KEYS`), are carried neither onto the account nor into the character's cache. The report names what was ignored. An account banned at the source, for good or until a time still to come, imports as any other and logs in unbanned (`ImporterTest.source_bans_and_mutes_are_ignored`, a database's; `WebsiteExportTest.an_export_banned_at_the_export_imports_with_no_sanction`, an export's) |
| The name is chosen at import time | `importOne(src, id, source, name)` takes it. It must pass registration's tests for the realm's conf (the name set, two to twelve characters, the disallowed words under `char_name_can_contain_mod` and `char_name_can_equal_global`, CharacterCreateRequest.java:50-60, :133-160, :317-394) and be free across the deployment by name and by base-37 hash, else it is refused at "name". Each import makes a new account. A name other than the old one leaves the old one as the account's former name, with an `account_former_names` row (VOLUNTARY, or CAPITALIZATION when only the case changed, UsernameChangeType.java:6-13) |
| A reserved name forces a new one (2026-11-15) | The tests above are upstream's reserved names: a staff word ("mod", "admin", "moderator", "owner", "jagex" and the rest) alone or set apart by a space, "global", "invalid name" (CharacterCreateRequest.java:317-394), refused under every upstream conf, which all set both flags false. An old name like "Mod Bob" is refused at "name" ("Mod Bob is not allowed"), and the chooser is asked for another: the console prompt asks again, `--old-names` gives the account up, the admin API answers 422 for the website to ask. A repeat is refused at "repeat" before the name is tested |
| Upstream staff are not fastrsc staff (2026-11-15) | The `group` hook's answer is the account's `rank`, which holds in every realm (D-import-staff). Its default: every source group but 10 imports as 10, the report naming it ("source group 1 (Admin) imported as 10"). The mapping is the operator's (`import_group.<n>`) |
| Imported clans start empty (2026-11-15) | `clan_players` is kept aside in `import_leftovers`, and the report names it ("clans start empty: the source's clan membership [clan 1 rank 1] kept aside, not carried") |
| The realm map is configuration | `import.<source> = <realm>` in the deployment config (`DeploymentConfig.imports`), each realm among `realms`; a source not named is refused at "realm". `backbone/deployment.example.properties` is the user's deployment: Preservation and Uranium to `authentic`, Cabbage and Coleslaw to `cabbage` |

`importAll(src, source, NameChooser)` asks a `NameChooser` for each account's name, first with no refusal and again with
each one, until a name is taken up or it gives up (null). What refuses whatever the name (no realm, a staff group or
auction rows the policy refuses, an earlier import) refuses before anyone is asked. A name that breaks the rules or is
held is answered before any row is written (`nameRefusal`); only one taken in between, by a registration or another
import, leaves a refused row. `NameChooser.OLD_NAME` takes the old name and gives up if it is refused;
`NameChooser.prompt` asks on a console, an empty line keeping the old name.

**The command line**, until the hosting UI exists: `fastrsc.backbone.importer.ImportCli [--old-names]
<deployment.properties> sqlite <upstream.db> <source server> | mysql <url> <user> <password file> <prefix> <source server>
| website <export.zip>`, on the deployment jar's class path. The config gives the database, the realm map, the hooks'
answers and, for each mapped realm, its first world, whose conf and item definitions shape the realm (`Importer.Realm`:
the skill columns, their starting levels, each wearable item's wield position, the name rules, the bank's stacks). It declares the config's realms first, as
a world's boot does, so it can import into a deployment no world has yet booted on. The password file's first line is
the password; an empty file is none.

**Worlds already running** learn of each account an import makes as of a registration: its account message (name,
former name and rank, realm "" as for every account, as a world's boot reads them) goes on the bus from world 0 inside
the import's transaction (`Bus.announceWithin`). `ImportCli` writes to Postgres's bus unless the config's bus is memory.
At the tick boundary after the bus's step brings it, each world's account index holds the name, so a friend request for
it is taken there that was refused as an unknown player before (`ImportReachesRunningWorldsTest`, two worlds in
lockstep, with `-Pfastrsc.dataRoot`).

**Policy hooks** (`ImportPolicy`), each asked only when its question arises, and answered from the config
(`ImportPolicy.configured`, the keys below beside the realm map):

| Hook | Asked when | Answers |
|---|---|---|
| `realmFor` | always | the realm map's realm (`import.<source> = <realm>`), or none (refuse) |
| `group` | the source group is not upstream's USER (Group.java:16) | 10, a player (the default, the user's decision); per source group `import_group.<n>` = a group of upstream's (Group.java:20-30), `keep` or `refuse` |
| `market` | the account has auctions or auction claims | `import_market` = `carry` (the default, the user's decision), `bank`, `drop` or `refuse` |

`carry`, the user's decision (2026-11-15): the account's auction house comes over into its realm's, which every world
of the realm serves (`auctions` and `auction_claims` under the realm's id), under the realm's next ids (`auction_book`),
in the import's transaction with the character, the rows announced on the bus with it so running worlds take them:
- **A listing still on sale** (`sold-out` 0, MySqlQueries.java:210-211) becomes a listing of the new character (its id
  as `seller`, its name as `seller_name`), with its item, its `amount`, what is left of it (`amount_left`), its price
  (for the whole of what is left, BuyMarketItemTask.java:52-53, :101) and its buyers.
- **A claim not collected** (`claimed` 0, :200-201: a sale's coins, a cancelled or removed listing's items) becomes a
  claim of the new character's (its id as `character_id`), with its item, amount, times and explanation, collected at a
  banker as any other.
- **Nothing is carried twice or lost:** a sold-out or cancelled listing has nothing left to sell (a cancel's items
  are its claim, CancelMarketItemTask.java:52-56) and a collected claim nothing left to give, so neither is carried;
  every source row is kept aside whole, and nothing goes to the bank. The report lists each row carried, with its new
  id.
- **What cannot map exactly:**
  - **Time.** A listing's and a claim's times (`time_ws`, `claim_ws`) stay the source's epoch seconds. A live world's
    wall time is the host's clock (`clock_origin` unset), so the two are on one scale; a world with a set origin shows
    other hours left.
  - **Expiry.** Upstream's listings never expire (`TIME_LIMIT` is `Integer.MAX_VALUE` seconds, MarketItem.java:4-6),
    so there is no remaining time to carry; the hours left the house shows come from the time as upstream's do.
  - **Buyers.** The `buyer_info` text names the source's buyers, who may have come over under other names or not
    at all; it is history only, read by no rule.
  - **Ids.** Upstream's `seller` and `playerID` are its own account ids; the new ones are the character's, so an
    item listed by another source account for this one does not follow it.
- **A realm with no auction house** (its conf's `spawn_auction_npcs` off, the authentic realm's): the account's
  auction rows go to the bank instead, as `bank` puts them, and the report says so. Only a source with the auction
  house's add-on tables (`add_auctionhouse`) holds such rows: a Coleslaw or Cabbage database, MySQL or SQLite, or a
  website export of one (its `playerdata.db`). The authentic realm's sources run without the house: a real Uranium
  export has none of its tables (Real exports, below), and Preservation's conf has it off (preservation.conf:179), where
  upstream's market is null and nothing can list. So with `deploy/import.properties`' map nothing reaches this case; it
  guards a Cabbage source mapped to the authentic realm.

`bank`: each listing still on sale (`sold-out` 0, MySqlQueries.java:210-211;
a cancel sets it too, :205) gives its `amount_left` of its item, and each claim not collected (`claimed` 0, :200-201: a
sale's coins, an expired listing's items) its item and amount, into the character's bank in id order, each as
`Bank.add` puts an item (Bank.java:44-133): onto the first stack of the id below 2³¹−1, the overflow a second stack, a
new stack only while the bank holds fewer than the realm's stacks (`World.maxBankSize`, World.java:147: 48, 192 on a
members world, 1,592 with custom banks). What does not fit is kept aside (`auction_returns`), and the source's listing
and claim rows are kept aside whole; the report lists each return. A cancel and a collection put them in the bank
the same way (CancelMarketItemTask.java:52-56, PlayerCollectItemsTask.java:40-48).

`ImportPolicy.builder()` replaces one answer at a time, so a decision is one line where the policy is built.

**The website export** (`WebsiteExport`, Website-Portal PlayerExportService.php:57-163): `data.zip.gpg` is verified with
Bouncy Castle against a trusted key (the website's, shipped as `export-signing-key-2023-02-16.gpg`, key
`2E3225A88AD92DF1`), and only the signed inner zip is read; the outer copies never are. Its players row has the ban, mute
and offences reset to 0 (PlayerExportService.php:188), so they come from the signed `metadata.txt`, with its Server and
Timestamp. `importInto(importer, export, scratch, names)` goes through `importAll`, so an export takes the same rules as a
database: its Server through the realm map, once ever, its bans and mutes ignored, the name chosen. `WebsiteExportTest`
checks a Bouncy Castle-signed export, a tampered one, an untrusted key, the shipped key, and an export signed by `gpg`
itself (as the website's gpg.php signs) imported end to end under a chosen name, then refused as a repeat.

**Real exports.** A real Uranium export and a real Coleslaw export verify against the shipped key. The format they
show: `metadata.txt` has `GPG Link` and `GPG Archive Link` lines after the five keys, and `Banned` holds epoch
milliseconds; a ban that ran out before the export is recorded and makes no sanction and no report line, as it no longer
refuses a login (LoginRequest.java:254-262). The password is `$2y$10$` bcrypt with no legacy salt, and every item has
durability 100. A Uranium export's database has none of the add-ons' tables (`auctions`, `expired_auctions`,
`bankpresets`, `clan`, `clan_players`, `equipped`), and both have the `harvesting` and `runecraft` columns. Each export,
imported with `ImportCli --old-names`, came over field for field and was refused as a repeat. Logged in to a world of its
realm, with a password the operator set, each was sent its tile, inventory, skills, quests, settings and friends, and on
opening, its bank, as the export held them. `an_export_shaped_as_the_websites_imports_what_it_holds` holds that format
with no real data.

**The fixtures.** `ImporterTest` runs on a SQLite database made as the reference makes its embedded SQLite at boot (the
whole of `database/sqlite/core.sqlite`), then upstream's SQLite patches and add-ons (`UpstreamFixture`). The MySQL tests
run on MariaDB 11.4.5, embedded (MariaDB4j 3.3.1, the server's binaries from Maven Central, unpacked once under
`-Pbackbone.mariadbDir`, by default `~/projects/openrsc/fastrsc-data/mariadb` where `fastrsc-data` exists, else
`backbone/build/mariadb`; a 64 MB buffer pool), the server
upstream's own deployment runs (docker-compose.yml). `UpstreamMysql` makes each database as that deployment does: created
with the server's default character set (`make create-mariadb`, latin1 on 11.4, so `ironman` and `db_patches` are
latin1), core.sql and the seven add-ons through MariaDB's own client (`make import-custom-mariadb`, Makefile:139-148),
then what the server's boot does (Server.java:379-387): the nine patches in date order, `_PREFIX_` replaced by the
prefix (JDBCPatchApplier.java:90-104), each stopping at its first error, each recorded in `db_patches`. The prefix is
upstream's default, none; a prefixed database is made by renaming every table. Both fixtures take the same seeds
(`UpstreamDb`).

**What the MySQL path was tested with** (`MysqlImporterTest`):
- **The round trip.** Eleven accounts seeded alike into upstream's SQLite and MySQL schemas, imported into two fresh
  deployments, give the same rows in every table, compared row by row (all but the columns the database's clock fills):
  ImporterTest's six (inventory, equipment, bank, quests, cache keys of all four types, friends and ignores, former
  names, recovery questions and their pending change, contact details, recovery attempts, a ban, a mute and offences
  ignored, a staff group, auction rows, a name a registration holds), then a NULL in every nullable column the reader
  reads, a NULL group, a bank of 1,200 slots with a stack of 2³¹−1 and item ids past 2³² (2023_12_23's `BIGINT`), worn
  items with ids past 2³¹, two- and three-byte UTF-8 in utf8 columns and Latin-1 text in a latin1 table, and a stack past
  an int (refused at "read" on both). MySQL alone also holds an operator's column with a zero date.
- **The rules**: no realm mapped refuses all; the user's realm map from `deployment.example.properties`, an unmapped
  server refused; a name chosen and asked again while held or against the rules; once ever, again from MySQL and from the
  same accounts in SQLite under the same server in another case, and two importers at once on their own connections.
- **A table prefix** reads as no prefix: the same rows.
- **Older schemas**: a pre-5.0.0 one refused, nothing written; one without the iron man patch read from `players`.
- **A lost source** stops the import and records nothing.
- `ImportedCharacterTest` (`-Pfastrsc.dataRoot`): a character in MySQL, brought over by `ImportCli`'s `mysql` path on a
  deployment config, logs in to a Uranium world over a socket with its upstream password, is sent its inventory (coins
  and a worn dagger) and skills as upstream held them, walks, and its logout saves the tile it walked to.

## Accounts and the admin API

The user's decisions of 2026-11-15 (design §2, §9): a future website writes accounts, and until then the operator has
helper tools; players submit their own exports through the website; the website calls an internal admin API, here a
proof of concept. One class does the work for both, `fastrsc.backbone.admin.Accounts` (an account change's and a
rename's rows `AccountRows`', which the staff commands in game write too), over the config file the importer reads
(`Operator`: the database, the bus, the realms declared, each realm's name rules from its first world's conf, the
importer made at the first export):

| Change | What it writes | Rules |
|---|---|---|
| create | an account, its rank 10, its free session (`PgCharacterStore.insertAccount`) and its character in every realm (`newCharacters`), never logged in, so its first login opens the appearance screen | the name by registration's rules under every realm's conf and free by name and base-37 hash across the deployment; the password 4 to 20 characters (CharacterCreateRequest.java:166), no space at either end (every login reads it trimmed), hashed as a registration hashes it |
| password | `accounts.password` | the same length; hashed under the account's legacy salt, as a password change hashes it (`Passwords`, over `Logins.hashPassword` and `checkPassword`); made whoever is online, as only a login reads it |
| group | the account's `rank`, in every realm, as an account change | `::setgroup`'s (Event.java:986-1055): a group of upstream's by id or name, ignoring case; the operator in the Owner's place, so no one is made an Owner (0) and no Owner's group changed unless the operator says so (`--owner`, `"owner": true`): upstream allows neither to anyone (:1034); tested on the account's row as it stands locked |
| ban, unban | the account's `banned_until_ms`, in every realm, as an account change: -1 for good or now plus the minutes, replacing the ban it had; an unban sets 0 and answers 1 when there was a ban, else 0 | a login answers 12 or 11 for it (LoginRequest.java:254-263) |
| mute | the account's cache keys (`accounts.cache_key`, `cache_type`, `cache_value`), in every realm, as an account change: `mute_expires` and `global_mute`, or `global_mute` alone, as Long values (-1, 0 lifting it, or now plus the minutes), a key already there keeping its type | the offline mute's values (PlayerModerator.java:293-371, GameDatabase.java:1108-1127, MySqlQueries.java:215) |
| rename | `renamePlayer` (MySqlGameDatabase.java:179-221) through `AccountRows.rename`: the account's name, hash and former name, every `account_friends` entry of the old name and every `account_ignores` entry of its hash, an `account_former_names` row (VOLUNTARY, INAPPROPRIATE, or CAPITALIZATION for the same name in another case), the version, its staff row and its notification | the new name by registration's rules (upstream's `::rename` tests only its length and use, Moderator.java:547-590) and free; a player online renamed at their logout by the world holding them; refused for a clan member, whose clan every clan world holds by name, and while a world that is down or stale holds the session |
| lookup, name | nothing: the account (its group, its ban's end and its two mute values), its session, its characters (realm, id, last login and IP), former names, whether recovery questions are set, and imports; whether a name could be taken | |
| an export (the API) | `WebsiteExport` then `Importer` under the config's policy, the name the website gives or the old one | the importer's rules: a reserved or held name refused for the website to ask again, a repeat refused |

**No realm.** The rank, the ban and the mutes are the whole account's (docs/account-changes.md §8, Q1 to Q3): the
command line's `group`, `ban`, `unban` and `mute` take no realm, `--realm` being a usage error, and the API's group,
ban, unban and mute take none either. A request that names one is refused with 422 rather than made in every realm.

**The account changes**, the group, a ban, an unban and a mute (docs/account-changes.md §4.2), each run
`AccountRows.change` in one transaction from world 0, as a world's staff commands run it from theirs. A ban reads the
session first under a share lock, which orders it against claims, then the account's row is locked `FOR UPDATE` (the
group and the unban lock it first, to test `::setgroup`'s limits or read the ban lifted on the stored values); the
change is written with `version + 1`, with its `staff_actions` row (world 0, the account, the version, the issuer: a
ban's `--by` (else `operator`) or `"by"` (else `admin-api`), `operator` otherwise; the action `setgroup`, `ban`, `unban`
or `mute`; what it set, a ban's with the world it kicks); and `StaffOrder.AccountChanged`, the account's state after it,
goes on the bus inside the transaction, so every running world is told exactly when it commits. None refuses a player
online: no save writes the account's row, and the world holding the player takes the state into its play (Staff orders,
below), a ban's with the kick of the session it read held. The held session's epoch is left alone, so its world's saves
go on; a claim after the change takes the account's state as it reads it then.

**A password** is set whoever is online (`docs/account-changes.md` §4.8): only a login reads it and no save writes it,
so it takes the account's row lock alone. **A rename** of a player online is parked with the world holding it, as
`::rename`'s is (above): the command line says "Bob is online: renamed to Robert at their logout", the API answers
`"atLogout": true`. A session held by a world that is down or whose heartbeat is stale, which may never run it, is
refused: "Bob's session is still held by world 1 (Authentic 1), whose heartbeat is stale or which is down: try again
once the deployment frees it (expiry_seconds)". Players listing the account are no bar, since their worlds follow in
memory. A rename is one transaction: the session rows locked (made first if missing) from the test to the commit, as a
login's claim locks them, so no login slips in between; the change; and the free sessions' epochs moved on, so a login
that read a character before the change reads it again at its claim (a claim reuses a read only while the epoch and
the character's save sequence it saw stand), a held one's kept so its world's saves go on. Neither writes a character's
row. A rename's notification carries the previous name, which every running world's account index and staff index
retire for the new one. An account made goes on the bus as `Wire.ACCOUNT` from world 0, inside the transaction, as an
import's does.

**Staff orders** (`StaffOrder`, `Wire.STAFF`): what upstream's one world does to its own online player when staff
change it, and what its one database shows every staff lookup, sent to the other worlds, which apply each at their
next tick boundary (`GameServer.staffOrder`).
- `AccountChanged`, every account change's and rename's, a staff command's on a world or the tools': every world but
  the one that made it takes the state into its account index when its version is later than the last it took
  (`SharedBackbone.changed`), a rename's previous name retired first, and applies it, whatever the order's realm. Its
  player online there takes the rank as `setGroupID` sets it (Player.java:1985-1988) and the three mute keys into its
  cache (Player.java:1358-1366), after any change of its own play still being written; the world holding the session
  the change read held unregisters the player while it holds that epoch (a ban's kick, GameDatabase.java:467-469,
  :490-493) and tells it a command's lines; and for an account not online there, its staff index entry takes the
  name, rank, ban and mutes. Its held world and epoch, the world that wrote it and the lines are appended to the
  order's bytes and read only while bytes remain, so worlds of two jar versions read each other's.
  - `::ban` and the related-IP ban kick only the names upstream's world would have looked up and not found online on
    the banning world, not every name a `LIKE` pattern bans (`WorldDatabase.ban`), so the login after the kick meets
    the ban.
  - A mute by `::mute`, `::gmute` and `::muteall` of a player online on another world takes the online path there (One
    path for an account command, above): the player is told and its shadow mute set as upstream's online mute sets
    them.
- `RenameParked`, a rename of a player online on another world (Staff tools, above): the world holding the player at
  the order's epoch tells it the lines and renames it after its final save; every other world passes it over. A world
  of an older jar passes it over too, so through a rolling upgrade such a rename is lost, as a world's crash loses one.
  It names the staff member who asked (none for the account tools), whom the world making the rename then tells
  upstream's line for a rename made, "@red@<old>@whi@ was successfully renamed to @cya@<new>" (UsernameChange.java:
  79-81), by a `Told` to every world: the world holding that staff member then shows it, none when they are offline. An
  older jar's order names nobody, and an older jar passes a `Told` over.
- A character registered on a world or made with an account elsewhere (`StaffOrder.CharacterMade`, from `Logins.characterMade`, `GameServer.indexed` and `PgCharacterStore.newCharacters`)
  goes to every other world under its realm. A world of that realm puts it in its staff index, where its name then
  finds it; a world of another realm only where its index has no character of the account yet. So `::ban` and `::mute`
  name it on every world, whatever its realm (docs/account-changes.md §4.8). A world of an older jar takes its own
  realm's alone.
- **IP bans and IP mutes** (a deliberate deviation, D-ip-sanctions-shared; `IpSanctionsAcrossWorldsLiveTest`) are the
  deployment's, where upstream's are one world's memory and files (RSCPacketFilter.java:94-140, :198-323). The store
  (`IpSanctions`, beside the character store, on a writer thread of its own) holds what every world holds:
  `ip_sanctions`, a row per host banned or muted, for good or until its end in wall time (`expires_ms`); and beside it
  `ip_sanction_list`, the hosts kept for good, upstream's file, written under upstream's two tests (a ban for good of a
  host not banned adds it, a lift of a host banned takes it out) and one more, a ban for good of a host banned for a
  while adds it unless it is there (D-sanction-reach), which `::syncipbans` and `::syncipmutes` put back.
  Every ban, mute and lift on a world, a staff command's (`::ipban`, `::ipmute`) or the filter's own over a connection
  or packet limit (`network_flood_ip_ban_minutes`), and `::clearipbans`, `::clearipmutes` and the reloads, is written
  there and then sent to every world of the deployment, whatever its realm (`StaffOrder.IpSanctioned`,
  `IpSanctionsCleared`, `IpSanctionsReloaded`): the receiving filter takes the ban or mute as the first one holds it, a
  ban for a while to the same end (every live world's wall time is the host's clock, so an order delivered twice
  changes nothing), and an IP mute's lift sets the mutes of the IP's players online there to 0, as the commanding
  world does for its own.
  - **Their order.** Every change of a kind (ban or mute) locks the kind's row of `ip_sanction_versions` and bumps its
    version in its transaction: a host's ban, mute or lift, the filter's own, a host a data root's file brings, and
    `::clearipbans`, `::clearipmutes` and the reloads alike. So the kind's changes commit one at a time, and their
    versions are their commits' order. Each goes to every world, the one that made it among them, inside its
    transaction (`postWithin`): on Postgres's bus it is on the bus exactly when it commits. The memory bus has no
    transaction, so the order is queued there under the row's lock, before the commit, still in the commits' order; a
    transaction that then fails leaves its order sent, as the issuing world holds the change in memory already. A world
    applies an order only when its version is past the last of its kind it holds, and a world that boots holds the
    version its load read under a share lock of the row. So whichever order reaches a world first, every world ends at
    the kind's latest change: of a ban and a lift of one host at nearly once, the later commit; of a clear and a host's
    change, the host's change holds when it committed after the clear, and is cleared when it committed before. The
    issuing world applies its own command at once, as upstream's does, and its order when it comes back; an IP mute's
    lift of the IP's players' mutes is made by the issuer at the command, not again then. An older jar's order, which
    has no version, is applied as it comes. A world that boots, again or for the first time, holds what the store holds, a ban for a while to its end,
  and none ended by the world's wall time as it boots; so it holds what the running worlds hold, where upstream's
  restart reads its file: a host cleared by `::clearipbans` stays cleared at a boot until a reload.
  What a banned or muted host meets is upstream's on each world. A data root's `ipbans.txt` and `ipmutes.txt` are
  taken into the store at a world's boot, each host once (`ip_sanction_imports`, so a host lifted since stays lifted),
  the worlds already running told of each new host, and left as they are. A world on its own (`OneWorld`) has no other
  world and keeps upstream's files and memory, so recorded sessions replay as before.
- **The chat filter's lists** (a deliberate deviation, D-filter-words-shared; `FilterWordsAcrossWorldsLiveTest`) are the
  deployment's, where upstream's are one world's memory and three files (MessageFilter.java:27-126, :406-431). The
  store (`WordLists`, on a writer thread of its own) holds `filter_words`, a row a line of a file, a list's order its
  rows' position, a word on a list as often as a file holds it. A word command's sync (`syncBadwordsToDisk` and the
  rest, after `::addbadword`, `::addgoodword`, `::addalertword` and the removals) writes what it changed of the list,
  the words taken off and those put on, against the world's copy of the store's list, which it then makes the list as
  it stands, as upstream writes its file; with a staff row (`staff_actions`, action `filter_words`, detail
  `{"list", "removed", "added"}`, by the staff member's account). The change goes to every world of the deployment,
  whatever its realm (`StaffOrder.FilterWordsChanged`), ordered as the IP sanctions are, by a version per list
  (`filter_word_versions`) bumped as it commits: each other world takes each word off its lists and its copy of the
  store's, the first of it, and puts each on at their ends at its next tick boundary; the issuing world holds it
  already. A change is a delta, so the versions have no gaps and a world applies each after the one before it: on the
  memory bus, which posts each order after its commit, one can come early, and waits for its predecessor, or for 30
  seconds, after which the world logs the gap and takes it. A sync the store could not take puts the world's copy back,
  so the next sync writes it again. The reload each word command makes first, and `::syncgoodwordsbadwords`, read the world's copy of the
  store's lists, sorted as upstream's load sorts a file's, so within one world every list, filtered line and reply is a
  world on its own's (`WordFilterSharedTest`). The admin module (`admin.FilterWords`, `/v1/filter-words`) reads the
  lists, a staff read with its `staff_read` row (`StaffReads.filterWords`), and puts a word on or takes one off, for
  the staff member whose live map session's token the request carries (`X-Map-Token`, `Accounts.staffActor`; a
  session's id is no credential) and whose group holds `manage_filter` (Moderator and up unless `staff_rules` moves
  it), under the word commands' refusals, as a change of the store's with its staff row and order. A world that boots reads the store's lists; a data root's files are taken into the store first, each word once
  (`filter_word_imports`), as many times as the file holds it, and left as they are; the store out of reach fails the boot as the IP sanctions' does. A
  world on its own (`OneWorld`) keeps upstream's files and memory, so recorded sessions replay as before.
- **Rank** (a deliberate deviation, U165): a ban, a mute, an IP ban or an IP mute naming a staff member of the
  commanding one's rank or above is refused on the target's stored rank, the identity's in every realm, when the target
  is not online on that world: an offline target's from the staff index (`StaffRank.protects`), before anything is
  written, and one online on another world's by the store inside the account change; upstream tests only a target its
  world holds.

**A kind the jar does not have.** `SharedBackbone` passes over a bus message of a kind it does not know, and a staff
order of a type it does not know, logging the kind once: worlds of two jar versions run side by side through a rolling
upgrade (`StaffOrdersTest`). A newer world's new messages do nothing on an older one until it is upgraded.

**The command line**, `fastrsc.backbone.admin.AccountsCli <config.properties> <command>`: `lookup <name>`,
`name <name>`, `create <name>`, `password <name>`, `group <name> <group>`, `ban <name> <minutes>`, `unban <name>`,
`mute <name> <minutes>`, `rename <name> <new name>` (`docs/deploy.md`, Accounts). A password comes from
`--password-file`, the console without echo, or standard input, never an argument. A refusal prints why and exits 1;
a usage error, an unknown option such as `--realm` among them, exits 2.

**The admin API**, `fastrsc.backbone.admin.AdminApi <config.properties>`: the JDK's HTTP server on virtual threads, JSON
in and out, the contract `backbone/src/main/resources/fastrsc/backbone/admin/openapi.yaml` (OpenAPI 3.0.3), served at
`/openapi.yaml`. Every request carries the shared secret (`Authorization: Bearer`, compared in constant time; 401
otherwise); the server binds to 127.0.0.1 unless `admin.bind` names another, and will not start without a secret of 32
characters or more (`admin.secret_file`). Refusals are statuses: 404 no account, 409 online (a rename of an account
held by a world that is down or stale), taken or imported before, 422 against the rules (a realm named for the group, a ban or a mute among them), 400 a body
or export that does not read, 413 past `admin.max_export_bytes`, 503 the database out of reach. Each request is logged
by method, path and status; no body is.

| Endpoint | Does |
|---|---|
| `GET /v1/health` | up |
| `GET /v1/names/{name}` | whether a new account could take the name, and why not |
| `POST /v1/accounts` | create (`name`, `password`, `creationIp`, which registration's limit counts) |
| `GET /v1/accounts/{name}` | lookup: `group`, `groupName`, `bannedUntil`, `muteExpires`, `globalMute` (epoch ms, -1 for good, 0 none) beside the session, the characters, the former names and the imports |
| `PUT /v1/accounts/{name}/password` | password |
| `PUT /v1/accounts/{name}/group` | group (`group`, `owner`); answers `username`, `before`, `group` |
| `POST`, `DELETE /v1/accounts/{name}/bans` | ban (`minutes`, `by`), answering `until`; unban, answering `lifted` |
| `PUT /v1/accounts/{name}/mute` | mute (`minutes`, `globalChatOnly`), answering `until` and `globalChatOnly` |
| `POST /v1/accounts/{name}/rename` | rename (`newName`, `inappropriate`, `reason`, `by`) |
| `POST /v1/imports?name=` | a website export, the zip as the body |
| `GET /v1/logins?character=&account=&ip=&world=&from=&to=` | the login history's sessions, newest first, a page of `limit` (50, at most 500) from `before` |
| `GET /v1/logins/online?at=&world=` | the sessions open at wall ms `at` |
| `GET /v1/logins/ips?account=`, `GET /v1/logins/accounts?ip=` | an account's addresses, an address's (or a prefix's) accounts, the latest first |
| `GET /v1/login-refusals?name=&ip=&from=&to=` | refused logins, newest first, paged as the sessions |

**The login history's reads** (`docs/schema.md` §2.2, §3.8; `LoginHistoryReads`) are a staff member's alone: the request
names their world map session in `X-Map-Session` (and the address their request came from in `X-Map-Peer`), and it must
be live as the account stands now, or the read is refused 403 `denied`, a request with the shared secret and no session
included. The session's id is no credential, as the shared secret stays the API's one: it names whom the caller (the
map, a staff page) reads for, so that the reader's group decides what is shown. Every read goes through `StaffReads`,
as every staff read does: it takes the `sessions` capability (Moderator and above by default) and an address the
`see_private` one (Admin and above, upstream's `isAdmin`, as `::check` shows IPs; the one threshold of addresses and private
messages; `staff_rules` moves either), refused 403
`forbidden` below them; `ip`, `port`, `forwardedFor` and the client's `clientUid` are left out of every row for a
group without `see_private`; and each read writes its `staff_read` row, the reader's own. `ip` is an address (exact) or one with `/n` (`10.0.0.0/24`,
`2001:db8:1:2::/64`), at least a /8 of IPv4 and a /16 of IPv6, read as the range from its first to its last address on
`net`'s index. `/ips` and `/accounts` answer at most `limit` rows, the latest first, with no further page.

Checked by `AccountsTest` (each change on the database: the hash a login checks; a password made and a rename parked
while a world holds the session, the held epoch kept, a rename refused while a stale world holds it, and one of a free
session moving its epoch; the group and a mute made for a player online; `::setgroup`'s limits on the account's rank, its staff rows and notifications, a load taking it; bans as a
login reads them, a ban of a player online told with its kick; mutes as the account's cache keys; a rename everywhere
it is listed, a lister online no bar, and its refusals; a lookup; an export once under the rules), `AccountsCliTest` (each command's line and
exit code, a realm a usage error), `AdminApiTest` (every endpoint over HTTP on embedded Postgres, a realm refused 422,
the secret, the refusal to start without one, the spec naming every route), `LoginHistoryApiTest` (the reads' rank
rules, the address fields left out below Admin, a demoted moderator refused at once, reads by character, account,
address, /24 and /64 and /48, who was online at a time, pages, refusals) and `AccountsOnRunningWorldsTest` (with
`-Pfastrsc.dataRoot`: a Uranium world running, an account the command line makes is known to it at once and logs in; a
password change of a player online made and a rename of one made by the world after its logout, the group and a mute
made; a ban of a player online logs it out; after the logout the new name, a new password, a group and a ban are what
the next logins meet; a ban whose kick reaches the world after a login's claim took hold and before its join logs the
player out at the join).

## Engine wiring

A world boots on a `WorldHost` (`server`): `OneWorld`, a world on its own, which `WorldHost.onItsOwn()` finds on the class
path (`ServiceLoader`), or `DeploymentHost`.

- **A world on its own** (`OneWorld`) is a deployment of one world, realm `world`, number 1, in the Postgres database its
  `store_host` (host and port) and `store_database` name, reached as `store_user` (`postgres` unless set) with the
  password in `store_password_file` (`Settings.Store`). Upstream names its database the same way (`db_host`, `db_name`):
  a URL would not survive a conf file, whose reader sets nothing for a value with two colons (YMLReader.java:50-81). Its
  store is a `PgCharacterStore` with the same realm defaults as a deployment's world, its clans a `PgClanTables`'
  (above), its socials `LocalBackbone`'s, upstream's own scope, and its bus a `NoBus`, which no other world reads. A boot
  takes over from any earlier instance of its number; live, its heartbeat beats every 5 s with a 30 s expiry. Under
  `test_capability`, `store_scratch` makes the world a scratch database of its own on that server as it boots, through
  its `store_database` (`postgres` unless set), the schema's template cloned (`Database.scratch`: `CREATE DATABASE …
  TEMPLATE`, every sequence fresh), and drops it once it stops; no heartbeat runs, and its instance stays up for a day.
  `OneWorld.offline` opens a world on its own's database outside the world, for a tool or a test seeding it (`load`'s
  bench, `server`'s tests). `server`'s jar holds this module, all but the importer's source drivers.

- **The store.** `DeploymentHost.store` makes the world's `PgCharacterStore` once its config is read, with the realm's
  `RealmDefaults` as a registration makes a character (every skill at its minimum, hits at 4,000, group 10), on the
  tile its first login lands on (`GameServer.firstLogin`'s: 216, 744 on tutorial island, or the respawn point with
  `arrive_lumbridge`), where the site shows it until then; the engine's own registration keeps the players table's
  216, 451, which that first login moves it off as ever. A world on it names no `store_host`, `store_database` or `store_scratch` (`Settings.read`, `hostedStore`).
- **The backbone.** `DeploymentHost.backbone` makes its `SharedBackbone` from the store's accounts, the world's players as
  peers (`Friends.peer`, which lists its friend and ignore hashes) and the store's epochs; `accountWritten` is its `put`
  (`Backbone.put`). `Backbone.tickBoundary()` runs between ticks after `want_custom_walking_speed`'s polls and before
  the auction house. A host stepping worlds in lockstep reaches the backbone through `DeploymentHost.backbone()` for its
  `flush` and `catchUp`, on each world's game thread (`GameServer.call`).
- **A friend's status.** `Friends.sendFriendUpdate` reads `Peer.world()`: a friend online on another world shows 4 with
  that world's name to the custom client (design §8); one here shows 6 with this world's `server_name`, as upstream.
  The world's number, which an authentic client would be sent, is `Peer.world().number()`; no authentic encoder exists.
- **Hopping** is a logout and a login. The old world puts the player out of its world at the pass that takes its final
  row, then writes it with `saveAndRelease`; until that commits the new world's claim is refused and the login answered
  `ACCOUNT_LOGGEDIN`, and the client tries again. The old world holds nothing of the player that runs by then.
- **Fencing.** The world reads `WorldHost.fenced()` (`WorldNode.fenced()`) at each tick boundary. Once fenced it runs no
  more ticks and stops on a thread of its own (`GameServer.halt`): the live driver and the login passes stop, the
  connections close, and nobody is saved. Then the process exits with 75 (`GameServer.FENCED_STATUS`), its other worlds
  stopping with their saves, for its supervisor to boot the realm again: only a new instance takes the number back.
- **The heartbeat's thread is a platform thread**, never one of the JVM's virtual threads: those share a few carriers with
  every link, socket, feed and store lane, and a JVM whose carriers are all held would stop beating while its ticks run
  on, and be reaped (`CarriersHeldTest`). `CarrierWatch` logs an ALERT, with a crash report of every thread's stack, once
  a virtual thread it started has waited 5 s to run (`CarrierWatchTest`).
- **A save refused with `SessionLost`** (another world took the session): the player is let go with no further write
  (`Logins.onSessionLost`, `GameServer.sessionLost`). Refused at its logout, the player has left the world already, as
  its row was taken, and its session ends as lost; refused before (an autosave, a forced save, a maximum skill), it is
  logged out at once, between ticks, forced (the resets, the logout confirm, the connection closed), and leaves without
  the logout's save, running no tick more. `saving` stays set meanwhile, so no other save is queued for it. The policy is fastrsc's: upstream's
  catch keeps the player (PlayerSaveRequest.java:51-57), but there no other world can hold its session.
- **The shutdown's saves** of everyone online stay `save`s; the instance marked down then frees their sessions. A save
  that fails there is logged and the next player's goes on.

**Booting a deployment.** `fastrsc.backbone.Main <deployment.properties>`, the deployment jar
(`backbone/build/libs/fastrsc-deployment.jar`, `:backbone:fatJar`: the backbone, the server, the content and every
dependency). `DeploymentConfig` reads the file: the database (URL, user, a password file, the pool), the bus (`postgres`,
or `memory` when every world is in this JVM), the expiry, the heartbeat, the bus's retention, the realms, the JVM's
metrics endpoint (`metrics.listen`), per realm its data root, conf and overrides (`realm.<name>.data_root`, `.conf`,
`.overrides`), and per world its number, name (its `server_name` unless an override names another), realm, data root
and conf (its realm's unless it names its own), overrides (after the realm's), whether it takes over its number, its
store's lanes and its log directory. A world's `world_number` is its number, which no override may change. `Worlds.boot`
registers each world, starts its heartbeat, boots it on its `DeploymentHost` and starts its live ticks; `Worlds.close`
stops each, last booted first, with its final saves and then its instance down. Every world of a realm with
`spawn_auction_npcs` serves the realm's auction house.

**Players per IP, per realm** (the user's rule). `max_players_per_ip` counts the players logged in from a host across
the realm's worlds in the JVM, where upstream counts its one server's (LoginRequest.java:248-252, `getPlayersCount`), and
a login past it is answered upstream's IP_IN_USE, 6 (LoginResponse.java:11), at upstream's place among the checks. Each
world's packet filter keeps its own count as upstream's does, and tells each change of it (`PacketFilter.loggedInCounted`)
to its realm's `RealmPlayersPerIp`, held by the JVM's `Deployment`; the login check reads the realm's sum
(`Logins.playersOnIp`, the one change to the check), and a world's share leaves the sum at its stop. The limit is the
realm's: a world whose `max_players_per_ip` differs from the first of its realm in the JVM is refused at boot, and a
world's overrides may not set it (`DeploymentConfig`). 127.0.0.1 and an admin are exempt, as upstream's. A world on its
own counts its own (`WorldHost.playersPerIp`'s default). A realm split over several JVMs counts each JVM's worlds alone.

**Metrics.** Each world's `WorldMetrics` (server, `fastrsc.server.ops`) and each `WorldNode`'s place in the deployment
(the database's reach at its last heartbeat, the heartbeat's age, whether it is fenced, the worlds it reaped, the bus lag)
are shown at the JVM's endpoint (`docs/deploy.md`, Metrics). The bus lag is sampled by each live heartbeat: the messages
for the world past its reader's position (`Endpoint.readThrough`, `PgBus`'s position after each fetch) and how long the
oldest has waited, from `bus_messages.posted_at`.

**Stopping.** `Worlds.watch` is upstream's main thread for the JVM's worlds (Server.java:231-248, :320-329): once a
second, a world whose countdown (`::update`, `::shutdown`, the daily shutdown) has run out stops with its final saves,
and one whose countdown was `::restart`'s boots again as a new instance of its number; with no world left the process
exits 0, or 3 after the daily shutdown (`Countdown.exitStatus`), which the unit starts again. A stop of the JVM (SIGTERM,
`systemctl stop`) runs, with `stop_countdown_seconds` set, `::update`'s countdown and message on every world at once
(unless one already counts down), waits for it, then stops each world as before (`StopCountdownEngineTest`).
`server`'s `Main` does the same for a world on its own. A caller outside a command starts a world's countdown with
`GameServer.update(seconds, reason)` (`::update`'s message, the reason after it) or `GameServer.restart(seconds)`.

## Tests

`:backbone:test`, 197 tests, on one embedded Postgres per test JVM (16 MB of shared buffers; the test fixtures'
`TestPostgres`) and a fresh database per test, and for the MySQL path one embedded MariaDB per test JVM (a 64 MB buffer pool, `-Pbackbone.mariadbDir`), a fresh
database per test. The engine's suites boot real Uranium worlds and run only with `-Pfastrsc.dataRoot=<a data root>`, with
`-Pfastrsc.testHeap=1g` for two worlds in one JVM. Those that boot the deployment's `Main` in a JVM of their own
(`StopCountdownEngineTest`, `SocialTwoJvmTest`, `EngineOnBackboneTest`, `WorldDeathTest`, `WorldDeathPathsTest`) pass its
live check, so that data root is one `DataRootTool` assembled (`docs/deploy.md`, The data root), with the confs the
suites name (`uranium.conf`, `rsccoleslaw.conf`, `rsccabbage.conf`) copied beside its files, which the check leaves
alone. Each test JVM links it into a root of its own with a fresh login pair and the manifest written again for that
pair (`LiveRoot`):

| Suite | Tests | What |
|---|---|---|
| `StoreTest` | 12 | every field loaded back as saved, the security rows, the security changes (each row's fields, and no password, hash or answer in any column), dirty tracking (a preset slot among the rows), a save with no presets leaving the stored ones, a save without a session, the login stamp and a cache write each changing only its rows, former names, deployment-wide names, a realm's boot making its character for every account without one, a registration making one in every realm, and another realm's identity without defaults |
| `ScratchTest` | 3 | scratch databases (a replay's): ids afresh in each (characters 1 and 2, the first recovery attempt, the world's first instance), six made at once from the one template, a dropped one gone |
| `SessionsTest` | 22 | two worlds in one JVM: a hop, a claim reading the character again when the session moved since the login's read, a rename moving a free session's epoch and keeping a held one's, a held session refused on its own world too, across realms, the epoch on every save, a crash's expiry and roll-back, a take-over, a release, a clean stop; and with a third world behind a proxy, the lost claims, releases and final saves of Sessions, above |
| `BatchTest` | 6 | grouped commits: saves asked for together in one transaction, one stale epoch skipping only that character, a holder moved under a save in flight refusing it, a world that lost its session writing nothing, two worlds racing one identity, a transaction cut short mid-batch |
| `ClaimRaceTest` | 3 | simultaneous claims of one identity, every other one after a login's read (the one-statement claim) and the rest after a load: on one world, on three worlds in one JVM and on three worlds in three JVMs, exactly one claim granted a round |
| `PartitionTest` | 6 | a world behind a cut TCP proxy can no longer write; a claim reaps a stale holder first, so its group save commits no member, with and without the read just before; a fresh holder is never reaped by a claim; an account change waiting out an outage tells its issuer once, before the reply; a rename waiting out an outage likewise |
| `AccountStateTest` | 15 | the account's state: a holding world's save never writes over an account change made elsewhere, the state the same in every realm, the experience cap's first times stored; a change asked again after its commit landed writing nothing again, a conditional key change leaving a later value, a ban committed while a claim waits in the claimed row, a save read again after a rename, a claim after an offline move reading the new tile; a command's change tested on the stored rank and reaching the world holding the target, a rename of an account another world holds parked there, a copied password an account change; a rename made under a held session only for its player logging out, made once, never onto a taken name, never parked with a stale world; a close not held up by a change and a rename waiting out an outage |
| `SocialEntriesTest` | 4 | friends and ignores by entry, a rename on one world of an account a lister on the other names: the lister's saves from a memory still holding the old name (entries taken off before it and others added) never write the renamed entries and load the ignores in the list's order; from a memory that followed the rename, the ignore moved to the end once; a rename to a name an ignore list already names keeping every entry in its place; a list naming the renamed player twice loading the new name twice (D-ignores-by-entry) |
| `BusTest` | 11 | one order on both transports, a message from no world on both (a rolled-back one never arriving), keyed state and world-down on both, a live reader cut three times, a live reader reading once a tick under a write every 5 ms, a resync after pruning, a live writer dropping a batch the database refuses and writing on, a batch whose commit answer was lost arriving once |
| `OutageTest` | 3 | which failures are the database out of reach; an outage logged as it starts and as it ends, not on every try; a closed database opening no connection of its own, out of reach as its closed pool |
| `OutageResumeTest` | 2 | Postgres stopped and started under three JVMs' worlds: the two that come back resume, unreaped, the third reaped an expiry later (Outages, above); a world's heartbeat beating while its pool has no connection to give it |
| `CarriersHeldTest` | 1 | every carrier of a JVM's virtual threads held for three expiries beside another deployment's reaping world: the held world beats on, from its platform thread, neither reaped nor fenced |
| `CrossWorldTest` | 3 | the socials scenario across three worlds and two realms; the same log on every run and either transport; a logout answered after a boundary leaving its player offline everywhere |
| `IndexedSocialsTest` | 2 | seeded scenarios on three worlds of two realms (thirty accounts logging in, out and hopping, adding friends, changing privacy, messaging, a world stalled behind the bus's pruning and resyncing): the notices through the friend index and the marked presence sweep against the walks they stand for, every world's log and every bus message equal; and the Postgres bus against the in-memory bus, nothing pruned, every log equal |
| `ClanStoreScaleTest` | 3 | the record's ops decided on the clans they read as on every clan (a full clan, 400 ops racing the rules, folds only Java's comparison makes); at 10,000 clans each op reads a handful of rows; the latency at 10, 1,000 and 10,000 clans |
| `ClanStoreTest` | 2 | a rank change of the leader in any case refused as the leader's own; a clan with no leader refusing rank and settings changes |
| `ClanBookTest` | 6 | the deployment's clans on two worlds in lockstep and a third booting mid-way: one order, a race refused and settled, renumbering, the record equal; the same on every run and either transport; a create read back before the op behind it; an op the record fails on refused and logged once, in lockstep and on a live writer, the op after it written; a live create whose commit answer was lost applied once |
| `TwoJvmTest` | 1 | two worlds in two JVMs, the child killed |
| `ImporterTest` | 17 | no realm mapped refuses and reports; the user's rules by default (a held or reserved old name refused at "name"); staff as players, the group mapping kept, assigned or refusing; auction rows into the bank, a full bank's overflow kept aside; clans left behind; source bans and mutes ignored, a ban for good and one in force importing with none; bank presets from a SQLite server's quoted hex text and from BLOBs, the stored report as printed, the rows no load could read and a realm without presets keeping them aside; a chosen name checked and asked again (held by name and by hash, the name rules); a new capitalization; the console prompt; the realm map from the example config; the command line on a deployment config (with `-Pfastrsc.dataRoot`); an account whole; each policy's other answers; once ever, two importers at once importing once |
| `MysqlImporterTest` | 6 | upstream's MySQL schema on MariaDB: the same rows as from SQLite for eleven accounts and the edges, every table compared; the rules on the MySQL path; bank presets from BLOBs as from a SQLite server's quoted hex text; a table prefix; older schemas refused or read; a lost source stops the import |
| `ImportedCharacterTest` | 1 | a character imported from MySQL by the command line logs in to a Uranium world and plays (with `-Pfastrsc.dataRoot`) |
| `ImportReachesRunningWorldsTest` | 1 | a character imported by the command line while two worlds run in lockstep: refused as a friend before, taken on both at the boundary after the bus brings it (with `-Pfastrsc.dataRoot`) |
| `WebsiteExportTest` | 6 | the signed inner zip only, tampering and an untrusted key, the shipped key, a gpg-signed export imported, an export of the website's shape (items at durability 100, a cancelled listing carried, a preset, an expired ban), an export banned at the export importing with no sanction |
| `AccountsTest` | 11 | the operator's changes on the database (Accounts and the admin API, above), and a login that read the character before one claiming the changed character |
| `AccountsCliTest` | 1 | the command line's lines and exit codes |
| `AdminApiTest` | 5 | the admin API over HTTP: the secret, the start without one refused, every account endpoint, an export, the spec against the routes |
| `AccountsOnRunningWorldsTest` | 5 | the command line beside a running Uranium world (with `-Pfastrsc.dataRoot`); a ban's kick that arrives between a login's claim and its join, met at the join; a rename reaching a claim not yet joined made only after the logout; a rename the holder makes itself moving its own listers; a rename onto a name taken meanwhile not made, the logout going on |
| `EngineOnBackboneTest` | 5 | the engine on Postgres over real sockets, two logins of one account at once, three rounds each: on one world, on two worlds in one JVM and on two worlds in two JVMs (the child `Main` on a deployment file), one let in and playing and the other answered 4 and closed, the epoch moving once a round. A fenced world lets its player go and writes nothing; a save refused with `SessionLost` logs the player out unsaved |
| `SocialTwoJvmTest` | 1 | two clan worlds in two JVMs on Postgres's bus, live over sockets: a global line each way, a clan made on one taking a member of the other by an invitation across them, its rows |
| `DeploymentSmokeTest` | 1 | two worlds of one realm in one JVM, live: a private message across worlds, a hop, tick times (`docs/engine-skeleton.md`, The live path) |
| `OutageEngineTest` | 1 | two Uranium worlds with players on both through Postgres stopped and started: the saves the outage met written after it, a logout's release with them, no world fenced, a private message across (Outages, above) |
| `HopDuringFinalSaveTest` | 1 | two Uranium worlds in one JVM: a hop while world 1's final commit is held by a lock on the row, refused while held, world 1 holding nothing of the player that runs meanwhile (out of its world list, its events stopped, nothing on the ground), the pack once on world 2 after (docs/item-integrity.md §15) |
| `RealmOpsEngineTest` | 1 | three worlds of two realms in one JVM: `max_players_per_ip` across a realm's worlds, answered 6, another realm and another host counting their own, a place freed at a logout; the metrics endpoint's worlds, realms, logins, refusals by code and deployment place; a session recorded (`want_pcap_logging`); a moderator's command posted to the staff webhook of the world that wants it |
| `StopCountdownEngineTest` | 1 | SIGTERM to a deployment's `Main`: the countdown sent at once, the logout at its end, the final save, every session free and the instance down, exit 143 |
| `DeployExamplesTest` | 6 | `deploy/`'s two realms' files (worlds, ports, no world turning the auction house off, metrics ports, the realm's conf), the importer's map, the tools' keys in the importer's file, and each realm's conf read as upstream's of the realm but for the lines its header names; an expiry under three heartbeats refused |
| `AuctionStoreTest` | 7 | the realm's auction house shared by two worlds' stores (`docs/auction-house.md`): two buyers racing for the last of a listing, one sale a round; a cancel refused as changed after the other world's purchase; refusals writing nothing; the book's ids across worlds; the rows on the bus with the transaction; an outage before the commit told not landed; a run of lost answers after it told landed from the mark; every test under the conservation invariant (`AuctionLedger`) |
| `SharedAuctionTest` | 7 | two Cabbage worlds in one JVM, live: racing for one listing; a sale, cancel and collection across worlds, the seller told over the bus; a seeded mix of operations from both worlds; what an operation holds out of reach until it answers (its saves and a joint save waiting, a second operation queued); a refused sale's items to the bank or a claim; a logout and a hop mid-operation; a lost answer through a cut proxy, landed and not; the invariant after each step and in the database once everyone logged out |
| `AuctionOperationDeathTest` | 8 | a Cabbage world killed (`SIGKILL`) at each point of a sale, a purchase, a cancel and a collection (waiting on a row the test holds, and just after its commit), a subclass per operation: the database the before or the after, each item stored once |
| `AuctionDeathTest` | 3 | a Cabbage world killed (`SIGKILL`) after a run of lost answers, and a buyer killed in the game while its coins are held: the database the before or the after, each item stored once |
| `MainTest` | 4 | the live boot's refusals: the test capability, `not_built=stop`, a setting the boot refuses, the reference's committed RSA pair |

In `harness`: `DeploymentReplayTest` (record/replay §10.11), two engine worlds through `EmbeddedDeployment` on either bus;
`SocialReplayTest`, global chat and clans across four worlds of three realms (clan worlds and others, one without the
global friend, a member hopping to a world without clans, content's `::c` and `::g`, a first login in a second realm)
recorded on Postgres's bus and replayed in this JVM and a fresh one, clean on every world and on the rows;
`AccountChangesReplayTest`, account commands from an administrator on one realm's world at players on another's (a
group, a mute and its lift, a kick, a ban refusing the next login and its lift, a rename parked until the logout, then
made and logged in under), recorded on each bus and replayed, clean on every world and on the rows, the two buses'
recordings the same on every world and on the rows but the bus's own (its tables, and the worlds' rows with their batch
numbers); `ClanCommandsTest`,
content's `::claninvite`, `::clanaccept`, `::c`, `::joinclan`, `::clankick` and `::g` on one world on its own (the
deployment jar's engine and content booted on `WorldHost.onItsOwn()`, a scratch database of an embedded Postgres), live
over sockets (each with `-Pfastrsc.deploymentJar`).
In `server`, every test with a store runs on a scratch database of the test JVM's embedded Postgres (this module's test
fixtures, `TestPostgres`), seeded through `OneWorld.offline`: `persist.ClaimTest` (a store of one world grants a claim
once until its release), `CountsTest`, `SaveRoundTripTest` (above) and `market.AuctionTablesTest` (upstream's auction
queries over a world's rows, a row taken only over an older version) with no data root; and with `-Pfastrsc.dataRoot`, `DuplicateLoginTest` (a world on
its own live over sockets: two logins of one account sent together, one let in and playing, the other answered 4 and
closed, three rounds), `BankPinLaneTest` (the login executor's bank PIN requests on a live world),
`BankPresetsLiveTest` (a preset saved in the bank there at the next login, and kept stored by a world without presets),
`ClansTest` (option 11 within one world, upstream's own scope, over sockets, a rank change naming the leader in another
case refused; the clans across a clean stop and a stop without its save),
`SecurityLaneTest`, `LoginLimitsTest`, `LoginPacketTest` and `LiveLoadTest`.
In `content-api`, with `-Pfastrsc.dataRoot`, `AccountCommandsElsewhereLiveTest`: two Uranium worlds of one realm and a
third of another, live over sockets, an administrator on the first. `::setgroup` of a player in the other realm, in
play there with the target's line, the rank kept through that world's final save, and of an administrator refused on
its stored group; `::mute` and `::muteall`'s linked account on the second world, told and in play; `::teleport` of a
player there refused and of an offline one written; `::copypassword` refused as online; `::kick` across realms and of
no one online; `::ban` with its logout; each staff log row naming the player and the character its world holds; and
`::rename` of a player on the second world parked until its logout, then listers on the first world and in the other
realm following in memory and their saves keeping it. Its rolling upgrade: the second world booted again as a world on
an older jar (its endpoint giving the orders it has no reader for an unknown tag) passes an account change over, logged
once, its player playing on as it was until its next login there takes the change; and passes a parked rename over,
so the player's logout renames nothing, as a crash loses it.

## Interface changes in `server`

A world on its own (`WorldHost.onItsOwn()`) behaves as upstream's, but for a second login of an account pending or joined,
refused (Sessions, above).

- `login.Passwords`: `hash` and `check`, the operator's tools' way to `Logins.hashPassword` and `checkPassword`.
- `Logins`: no password recovery (design §2): a forgotten password and a recovery attempt, custom or authentic, answered
  as for an account without recovery questions.
- `CharacterStore`: `claim(CharacterRow)`, `saveAndRelease(CharacterRow)`, `release(long)`, defaults that grant every
  claim with the loaded row, save, and do nothing; `PgCharacterStore` holds its world's claims. The security rows:
  `loginData` (password, legacy salt, ban), `ban`, `contactDetails`, `putContactDetails` beside the recovery calls;
  `addSecurityChange` and `securityChanges`, the audit rows `Logins` writes after each change made (a password
  change, recovery questions set or their change submitted, a pending change cancelled, contact details set or
  updated), apart from the change: a row that fails to write is logged and the change stands.
- `persist.WorldStore`, a store that is the auction house's too; both stores are one.
- `WorldHost`: the store, the backbone, `clanTables()` (a world on its own's clans, null by default), `fenced()` and
  `close()` (after the store's, at the world's stop) a world boots on; `WorldHost.onItsOwn()`, the backbone module's
  `OneWorld` from the class path (`WorldHost.OnItsOwn`); `GameServer.boot(host, …)`; `GameServer.halt()` stops a world
  without saving anyone. `Settings.read(raw, gameTick, hostedStore)` and `Settings.Store` (`store_host`, `store_database`, `store_scratch`,
  `store_user`, `store_password_file`). `WorldHost.store` takes the world's game clock.
- `Logins` takes the claim, releases it at the logout's save, and hands a save refused with `SessionLost` to
  `onSessionLost`; `Player.sessionLost`.
- `persist.SessionLost`: the exception a store refuses a save with.
- `Peer`: `world()`, `friendHashes()`, `ignoreHashes()`, defaults null; `Friends.peer` lists both.
- `Backbone`: `tickBoundary()`, `put(Account)` (defaults nothing) and the record `World(number, name)`;
  `elsewhere(Notice.GlobalMessage)` (defaults nothing) and `clans()` (defaults null: the world keeps its own).
- `Notice.GlobalMessage(channel, from, fromName, fromGroup, message)` and `Notice.Channel`.
- `GlobalChat.add(Player, String)`, the queue's one entry (content's `::g` included); `Friends` hands another world's
  line to `GlobalChat` and attaches and unattaches clan members at a login and after the logout's save.
- `social.ClanState`, `ClanOp`, `ClanBook` (with `Listener` and `Note`), `LocalClanBook`; `player.Clans` (option 11 of
  199 in `Packets`; `clanOf`, `byNameOrTag`, `allowed`, `invited`, `messageChat`, `createInvite`, `accept`,
  `joinRequest`, `removePlayer` for content; `keepIn` and `shutdown` for a world on its own); `Outbound`'s clan frames
  (112); `GameWorld.clanTag`, which `ViewUpdater` writes into the appearance. `persist.ClanTables`, which `PgClanTables`
  implements; `ClanBook.shutdown` (defaults nothing).
- `action.Content.Engine` carries the clans, global chat and public chat (`Chat`, whose filter and casing are public) for
  content-api's facades.

## Assumptions awaiting decisions

From `docs/plan.md` "Waiting on you", not decided here:

- **Clans and global chat** are decided (design §8): both span every realm and world (Global chat and clans across
  worlds, above).
- **Import policies** are decided (design §9, the importer above), staff, clans and auction rows (carried) on
  2026-11-15.

Introduced here, for the user to confirm or overrule:

- **A save refused with `SessionLost`** lets the player go unsaved: logged out at once, its logout's save skipped (Engine
  wiring, above).
- **An imported character under a new name** keeps its old name as its former name (friends lists show it), as upstream's
  rename leaves one.
- **The auction house** is the realm's, served by every world of it (`docs/auction-house.md`).
- **The heartbeat is the world instance's**, not each session row's (one write per world per beat instead of one per
  player); a session's liveness is its holder's.
- **Privacy and game settings** stay per character, as upstream's players table has them, while friends and ignores are
  the identity's.
- **A friend on another world** shows status 4 with that world's name to the custom client (and its number to an
  authentic one, once one is built); upstream never reaches across worlds (ActionSender.java:620-632).
- **The private message count** is per world, as upstream's is per server; a 203 client, which is sent the count alone,
  could see two worlds' messages share one.
- **The account index** holds every identity of the deployment in each world's memory.

Across worlds, where upstream has one world (Global chat and clans across worlds, above):

- **Another world's global line** is queued at the receiving boundary, ahead of that tick's own lines; its sender is
  shown with the receiving world's rank display and private message count. A sender hopped since is not shown it again.
- **Clan ops** are decided by the record in the bus's order. A world's own show at once and are put right at a later
  boundary if the record or another world's op says otherwise; a clan made here and not yet numbered shows its negative
  id in the clan list meanwhile. A create that loses a race is answered with upstream's own refusal.
- **A member on another clan world** is online to its clan (its unregistering window there unseen); its login sends the
  GUI and settings to online members everywhere, its logout the GUI. A member on a world without clans keeps its
  membership, sees nothing of it there and shows offline.
- **An invitation to another clan world** is made on the invited's world, its 60-second time-out there; the inviter's
  lines come back by name to wherever it is online, until its logout reaches the invited's world. One to a player on a
  world without clans is "Player is not online or could not be found!".
- **A member's icon on another world's clan and global lines** is the receiving world's rank display of its group and
  chosen icon; a private message's is the sender's world's.
- **The record** holds the clans as they stand in memory after every op, which is upstream's state after a clean
  shutdown (World.java:439-443): upstream writes a create with its table's default settings (ClanManager.java:159-182),
  the whole clan at an add, removal or rank change (Clan.java:46, :75, :100), and a settings change alone only at the
  shutdown. The clan list is sorted as a copy, upstream's in place (unobservable).
- **A world on its own** keeps its clans in its database, written as upstream's are (Global chat and clans across
  worlds, above).

## Worlds in lockstep

`fastrsc.backbone.embed.EmbeddedDeployment` is the deployment contract a lockstep host drives (record/replay §10.11):
several engine worlds of one deployment booted in one JVM on one database and one stepped bus, each world under the
server contract. Every world boots with the test capability and lockstep on; no heartbeat runs and an instance stays up
for a day, so nothing is reaped while the host holds the worlds. `exchange()` is the bus's step: each world's
`SharedBackbone.flush` in number order, then each world's `catchUp`, each on that world's game thread
(`GameServer.call`), and it returns what each world posted, which `Deployment.wrapEndpoints` taps (`PostedTap`: every
`post`, and every `postWithin` the bus took inside a store's transaction). `rows()` digests every table but
`schema_migrations`, each row's columns but its timestamps, which are the database's own clock, and but the ids of
`cache_keys`, `staff_actions` and `abuse_reports`, which concurrent writers (the store lanes, each world's game log
writer and the account changes) take in the order they commit. The deployment jar's
manifest names it (`Deployment-Contract`). The harness records and replays a deployment through it
(`rrec verify-deployment`, `DeploymentReplayTest`).

## Not done

- `::shutdown` and `::update` leave their JVM down once its worlds have stopped (exit 0), as upstream's process exits;
  the daily shutdown's exit 3 is started again by the unit. The death log (`DeathLog`) is not
  written. Abuse reports reach staff only in `game_reports` (no Discord).

- A friend's world number for authentic clients (no authentic encoder). `max_players_per_ip` counts a realm's worlds in
  one JVM, not across JVMs; the login rate limit (`max_logins_per_second`) is each world's, as upstream's is its server's.
- A forced rename at first login is not in the engine; a reserved name is refused at the import, so none is needed for
  imports. `accounts.rename_required` is the column that rename would have read: nothing in
  `server`, `backbone` or `content-api` reads or writes it, every row holds its default `false`, and it is kept, not
  dropped by a migration, for the website to mark an account whose name it wants changed.
- Imported clans start empty (the user's decision): `clan_players` is kept aside in `import_leftovers`.
- A database from before upstream's 5.0.0 upgrade is refused, not converted: upstream's `database/mysql/upgrades` run on
  it first.
- An import into a deployment on the memory bus reaches no running world: its worlds share a JVM the command line is
  not in, so they hold the identities it made only once they boot again, or, for the one the imported character logs in
  to, from its saves. A world on its own (`OneWorld`, whose `NoBus` nobody reads) is the same.
- A bank preset across sessions is checked by `server`'s tests alone: the reference's SQLite reads none back (U121), so
  no recording shows one after a load, and SAVED digests them empty. A reference patch for its embedded SQLite (read the rows inside
  the statement, unquote the hex) and recordings made after it would compare them.
- A clan whose rows already rank no member leader (made before the rank change above was refused) takes no rank or
  settings change, and the game's clan handlers read its leader as upstream's do, which throw on it
  (InterfaceOptionHandler.java:455, :476, Clan.java:69). Its leader is set in its rows by hand.
