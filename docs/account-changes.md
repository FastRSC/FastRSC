# Account changes

A design, built. Its questions are decided (§8, 2026-11-17). Steps 1 to 4 of §7 are built with the schema, and steps 5
to 9 after them: every test of §6 is written, the table naming the lockstep, rolling-upgrade and clock tests. A staff
log row of a target on another world names it (§4.9); a world on an older jar passes over an account change, which its
player takes at its next login there, and drops a parked rename. The user's direction: "since we are multi-world and
even multi-realm we should do such things differently. It seems much better to me for such commands to go straight to
the database, with a notification to make all worlds aware of it", and "it should be possible for an admin to setrank on
world 1 of realm A, while the target is logged into world 2 of realm B. It's all the same account after all."

This is one mechanism for every staff or operator action on another account. It covers rank, bans and unbans, mutes and
unmutes, kicks, IP sanctions, renames, passwords and security resets. Storage is stated as requirements (§4.12). The
tables are `docs/schema.md`'s, on branch `schema`, which takes this document as its input for account-level state.

The state described is `main` with `build1` (cross-world kicks, mute orders, rename retirement, shared IP sanctions) and
`integrity` (linked saves). **U** is upstream at `273e630b6`, `server/plugins/com/openrsc/server/plugins/authentic/commands/`
unless a path is given. **F** is fastrsc's content on `build1`, `content/src/main/java/fastrsc/content/plugins/authentic/commands/`.
Other fastrsc paths are on `build1` unless marked (main).

## 1. The rule

**Users** (`docs/2026-11-27-users-and-accounts.md`, V13): the rank, the bans, the mutes and the password below are the
account's **user's**, the person who may own several accounts. An account change of any account writes the user's row
and is a change of every account the user owns: each one's version moved on, its staff row and its notification, a
ban kicking each where it is held (`AccountRows.change`, D-user-state). A user owning one account, as a registration
or an import makes one, changes exactly as this document describes.

- **Account-level state is the identity's:** one value per account across the deployment, whatever realm or world. It
  is changed only by an *account change*: one transaction that writes the state, its audit row and a version, and posts
  one notification. No character save reads or writes it.
- **Every world holds a read-only copy:**
  - its account index, one entry per identity;
  - for each player online on it, the in-play copy that content and the engine read: `groupId`, and the mute keys in the
    player's cache, with upstream's bytes.
- **How a change is applied:**
  - The issuing world applies it to its own player at once, as upstream's one world does.
  - Every other world applies the notification at its next tick boundary: the holding world to its player, and every
    world to its indexes.
- **Character state stays the character's:** only the world holding the character writes it, through its saves.
  Nobody else writes it, except under the session lock while no world holds it (§4.10).

## 2. Inventory

Placements: **offline**; **here** (online on the issuing world); **elsewhere** (online on another world of the issuer's
realm); **other realm** (online in another realm, playing another character of the same identity). Every online test in
upstream's commands is `world.getPlayer(hash)`, which on fastrsc searches this world alone (content-api
`model/world/World.java:183-190`).

### 2.1 Account-level

| Item | Changed by (rank; U; F) | Read by | Offline | Here | Elsewhere | Other realm |
|---|---|---|---|---|---|---|
| **Group (rank)** | `::setgroup`, `setrank`, `group`, `rank` (Admin sets, Event views; U Event.java:174-176, :986-1058, limit :1037, `setGroupID` Player.java:1985-1988; F Event.java:175-177, :991-1063, facade Player.java:701-706). `::testreset`'s `group` (self, test capability; `server/.../player/TestSetup.java:68`, :200 (main)). The tools' `Accounts.setGroup` (Accounts.java:315-348). The importer's `group` hook (D-import-staff). Registration (10, or `auto_create_group_id`) | the login's answer code (Logins.java:1587 (main)); every rank gate in content (`getGroupID`); chat and appearance icons; presence (`mod`, `elevated`, `icon`); staff index: U165's `StaffRank.protects` (StaffRank.java:24-27), `queryLoadPlayerData`, `getProperUsernameCapitalization`, `linkedPlayers` (`::check`, the related-IP skips U SuperModerator.java:396, PlayerModerator.java:560); account index (`Wire.Account`, per realm); the tools' lookup | `::setgroup`: "Invalid name or player is not online". Tools: one realm's `characters.group_id` at once; `Wire.ACCOUNT` reaches account indexes, not staff indexes | in play at once (appearance, presence at the next boundary); store at the target's next save (Writes.java:103, :126); this world's staff index at that save (GameServer.java:826-845) | `::setgroup`: "not online". Tools: refused, "use the staff command in game there" (Accounts.java:624-630) | a separate value: each realm's character has its own group, so an admin in realm A is a player in realm B |
| **Bans** | `::ban`, `::unban` (Mod; U Moderator.java:92-95, :1191-1248, rank test :1241-1246, GameDatabase.java:464-482, MySqlGameDatabase.java:225-251; F Moderator.java:1192-1249, WorldDatabase.java:295-332). `::banall`, `::unbanall` (SuperMod; U SuperModerator.java:62-65, :310-407, GameDatabase.java:484-501; F SuperModerator.java:311-408, WorldDatabase.java:340-358). The tools' ban and unban (Accounts.java:354-404) | the login (PgCharacterStore.java:416-418; LoginRequest.java:254-263; Logins.java:1518-1522 (main)); staff index `banned` (`::check`); the tools' lookup | the realm's `sanctions` row at once; the tools may write the realm's or the deployment's | kicked at once (FORCED), row at once (U43: an unban no longer kicks) | build1: `StaffOrder.Kick` once the store has the row (WorldDatabase.java:365-383); the holder logs the player out at its next boundary (GameServer.java:1037-1042). main: plays on to its logout. Only names in this realm's staff index are found | in game: not found, since the staff index is the realm's (PgCharacterStore.java:839-847, `WHERE c.realm = ?`). Tools: a deployment-wide ban kicks in any realm (Accounts.java:394-395) |
| **Mutes**: `mute_expires`, `global_mute`, `shadow_mute` | `::mute`, `unmute`, `gmute`, `ungmute`, `muteall`, `unmuteall` (PMod and Mod; U PlayerModerator.java:53-63, `mute` :293-371, offline :365-372, pre-check :479-509, muteall :517-724; F PlayerModerator.java:297-375, :401, :488-518, WorldDatabase.java:163-282). `::ipmute`'s lift (U SuperModerator.java:666-669; F :677-683, WorldDatabase.java:390-403). The tools' mute (Accounts.java:413-446) | chat and global chat in play (`server/.../player/Mutes.java:13`, :30; GlobalChat.java:111-112; Friends.java:466-469); the pre-check and `::check` (staff index, WorldDatabase.java:151-155, :502-503); the login (cache rows) | cache rows of the realm's character at once; this world's index at once | in the cache at once; store and this world's index at the next save | build1: the row at once, then `StaffOrder.CacheLong` to the holder (WorldDatabase.java:252-265, GameServer.java:1043-1048); the target is not told, and no shadow mute is set. main: the row stands but does not bind until the next login. Tools: refused | not muted: the mute is the character's, and global chat spans realms, so a globally muted player talks on global chat from another realm |
| **Name, former name, former names** | `::rename`, `renameplayer`, `rp`, `rn`, `ren`, `renameuser`, `renamechar`; `::offensivename`, `inappropriatename`, `badname` (Mod; U Moderator.java:96-104, :528-650, pending at the save :605-606, PlayerService.java:102-105, `server/src/.../util/UsernameChange.java:34-82`). `::releasename`, `freeusername`, `freename` (U :106-107, :420-439). `::removeformername` (U :114-115, :454-470). F Moderator.java:+1 throughout; content-api `util/UsernameChange.java:36-75`. The tools' rename (Accounts.java:457-543) | everything: the login by name, friend and ignore lists, staff and account indexes, clans (by name), presence | rows at once: identity, others' friends and ignores, former names. This world's listers are updated in memory (`Friends.renamed`), others in the store. build1: `NAME_RETIRED`, `ACCOUNT` and `StaffOrder.Renamed` to every world | pending until its logout save, as upstream | renamed at once *while the player plays there*: the online test is this world's (UsernameChange.java:41-45, §3) | the same: the name is the identity's |
| **Password and salt** | `::copypassword`, `copypass`, `copypw` (Admin; U Admins.java:266-267, :3473-3513, online refusal :3482-3483, MySqlGameDatabase.java:381-392; F Admins.java:3527-3567, WorldDatabase.java:91-94, PgCharacterStore.java:913-923). The tools' `setPassword` (Accounts.java:294-307). The player's own change (U login/PasswordChangeRequest.java:93, :103; Logins.java:891-924 (main)) | the login lane (`loginData`); the player's own change reads the store, not the in-play copy | at once | `::copypassword` refuses: "is currently online" | changed while the player plays there: the online test is this world's. Harmless, since nothing writes it back | the same |
| **Recovery questions, contact details** | the player only, by packet (U login/RecoveryChangeRequest.java:135-137, net/rsc/handlers/SecuritySettingsHandler.java:55, :147, :165). fastrsc has no recovery (D-no-recovery). No staff path | the login lane | | | | |
| **Friends and ignores** (the identity's socials) | the player, through the holding world's save of the whole list (Writes.java:146-159); every rename of an account they list (`renamePlayer`) | the holder (memory), presence, the login | | | a lister online elsewhere keeps the old entry in memory (§3) | as elsewhere |
| **The session (kick)**: no stored state | `::kick` (Mod; U Moderator.java:1032-1068, no rank test :1042-1051; F :1033-1069). A ban's kick | | | forced unregister, then the logout save | "Invalid name or player is not online"; no order | the same |
| **IP sanctions** (deployment, by host) | `::ipban`, `::ipmute` (SuperMod; U SuperModerator.java:499-586, :601-669; F :500, :607), `::clearipbans`, `::clearipmutes`, the reloads, the packet filter's own over a limit | each world's packet filter | build1: `ip_sanctions`, then `StaffOrder.IpSanctioned` to every world (D-ip-sanctions-shared). main: the world's own memory and files | | | |

### 2.2 Character state

The world holding the character owns it. Upstream changes it only for a target online on its world. fastrsc ports those
commands unchanged, so a target anywhere else gets "Invalid name or player is not online".

| Kind | Commands (U; F) |
|---|---|
| Items | `::item`, `certeditem`, `bankitem`, `lemons`, `swapitem`, `stockgroup` (U Admins.java:968, :991, :1028, :1066, :1887, :3020; F +23 to +54) |
| Items, with an offline store path | `::wipebank` (U :1129, offline `itemPurge` :1153-1172), `::ritem` (:1628, offline :1730-1754), `::rbitem` (:1486, offline :1560-1587), `::wipeinventory` (:1796, offline :1839-1852); F `WorldDatabase.java:544-623` |
| Vitals | `::heal`, `recharge`, `hp`, `prayer`, `kill`, `damage` (U Admins.java:1302-1478) |
| Skills | `::xpstat`, `::stat` (U Admins.java:3147, :3313), `::currentstat` (U Event.java:182, :1060-1204) |
| Position | `::teleport` and its aliases (U Event.java:141, :326-482; offline `updatePlayerLocation` :439-446; F :327-483, WorldDatabase.java:531-536), `::return`, `::groupteleport`, `::returngroup` (Event.java:147, :197-201), `::summon`, `::jail`, `::release` (U Moderator.java:786, :1414, :1446), `::summonall`, `::returnall` (U :1339, :1400) |
| Quests, cache keys | `::setquest`, `::questcomplete`, `::setcache`, `::deletecache` (U SuperModerator.java:87-230); `::skull`, `::freezexp` (U Admins.java:2768, :2462; the latter writes the issuer's own key); `::invisible`, `::invulnerable` (U Event.java:153, :159); `::setlanguage` (U RegularPlayer.java:150) |
| Look, sleep | `::fatigue`, `::appearance`, `::forcesleep` (U Moderator.java:1276, :1316, :1171), `::robe`, `::becomenpc`, `::restorehumanity` (U PlayerModerator.java:821-1345) |
| Other | `::playertalk` (a chat line as the target), `::quickauction`, `::yoptin`, `::queuesleepword` |

No staff command sets iron man mode: only the player does (U PlayerAppearanceUpdater.java:116,
InterfaceOptionHandler.java:151, the tutorial's IronMan.java:74). A staff kill demotes a hardcore iron man as a side effect.

### 2.3 Realm-wide

- **Clans:** `::claninvite`, `::clankick` (U RegularPlayer.java:66-68, :529-580). Already the deployment's: one record,
  each op on the bus, applied by every clan world (`docs/backbone.md`, Global chat and clans).
- **The auction house:** only `::quickauction`, which opens the window.

### 2.4 The character save, field by field

What a save writes today (Writes.java:103-159) and where each field belongs:

| Field | Belongs to | Verdict |
|---|---|---|
| `group_id` (the head row, written at every stamped save, Writes.java:103, :126) | the identity | off the character |
| `mute_expires`, `global_mute`, `shadow_mute` (cache rows that differ from the store's image, Writes.java:239-253) | the identity | never saved with the character |
| friends and ignores (whole lists, Writes.java:146-159) | the identity's socials, written only by the holding world | stay with the holder, written entry by entry (§4.5) |
| x, y, fatigue, combat style, quest points, appearance, PK and NPC kill counts, skills, inventory, equipment, bank, bank presets, quests, kill counts | the character | stay |
| `last_login`, `last_ip` | the character (each realm's login) | stay. The staff index and the IP lookups read them |
| settings (block chat, private, trade, duel, camera, mouse, sound) | the character (`docs/backbone.md`, "Privacy and game settings stay per character") | stay |
| iron man mode, restriction, hardcore death | the character (a realm's game mode, set by the player) | stay |
| every other cache key: quest keys, `bank_pin`, `bankpin_optin`/`optout`, `return_x`/`y`, `is_jailed`, `invisible`, `invulnerable`, `pair_token` and the rest | the character | stay |
| `saved_at` | the save | stays |
| `username`, `password` in `CharacterRow` | the identity | already not written by a save. The in-play copies are the login's |

Readers that join on `characters.group_id` today, all of which move to the identity's rank:
- `PgCharacterStore.java`: the login's read (:419), `accounts()` (:675), `staffIndex()` (:839), `linkedPlayers` (:1230),
  a character's insert (:1328), the save's account message (:1691);
- `Accounts.java`: :200, :323, :338, :518;
- `Importer.java:349`.

## 3. The windows today

Durations: an autosave is 300 s on the Radium realm (`deploy/radium.conf:29`) and 240 s on cabbage
(`deploy/kimchi.conf:29`).

| Item | Stale reads | Lost writes |
|---|---|---|
| Group | This world's staff index, and the store, hold the old group until the target's next save, at most one autosave: U165's test, `queryLoadPlayerData` and the related-IP skips all read it. Other worlds of the realm hold the old group in their staff index **until the target logs in there or that world boots**, since no order carries a group (GameServer.java:1035-1077). So a moderator on world A can ban a player just made a moderator on world B (U165 reads A's index). Account indexes catch up at the save's `ACCOUNT` message (PgCharacterStore.java:1691). The tools' change reaches no staff index until a boot | None today, but only because every other writer refuses an online target: the holder's save writes `group_id` from memory every time. Any direct write while a world holds the character (the cross-world setrank asked for) is put back by that world's next save, within one autosave |
| Bans | Other worlds' staff index `banned` holds the old value until boot, since a refused login refreshes nothing: `::check` there shows the old state. The login itself always reads the store | None: no save writes `sanctions` |
| Ban and mute times | A timed ban or mute ends at the issuing world's game time (WorldDatabase.java:87, :326) or the wall clock (the tools, Accounts.java:359, :418). Every login compares it with its own world's game time (Logins.java:1520 (main)). A live world's game time is its boot's hour plus its ticks (GameServer.java:138, :401-402; GameWorld.java:478-479 (main)), so two worlds differ by up to an hour plus tick drift, and a 30-minute ban written on one can be over at once, or last 90 minutes, on another | |
| Mutes | Here: the store and this world's index hold the old value until the next save. Other worlds' indexes hold it until the target logs in there or the world boots, which leaves the pre-check (U PlayerModerator.java:479-509) and `::check` stale there. Other realm: never muted | build1's residue (S11): the holder's own write of the key before the order arrives, settled at its next save. main: a holder's save of a key it changed itself writes over the offline mute (permanent) |
| Rename | Listers online on other worlds see the renamed friend as offline, under the old name, **permanently** | A lister online elsewhere keeps the old entry in memory, and its next save that changes its list writes the whole list back with the old name: **permanent**. The tools refuse while any lister is online (Accounts.java:497-508); in-game renames do not |
| Rename of a player online elsewhere | The identity is renamed while the player plays there (UsernameChange.java:41-45). The holder keeps the old name in play. Its next save puts the old name back into its staff index (GameServer.java:836-837) and, from reading the code, into every world's account index through the save's `ACCOUNT` message (PgCharacterStore.java:1691), so other worlds' lookups follow the old name until boot. Not run | the indexes, as said |
| Password | None: the in-play copy is not read for a change, and nothing writes it back | None |
| Character writes to a stored character held elsewhere (§2.2's offline store paths) | `::teleport`'s, `::rbitem`'s and the wipes' offline reads see the stored row, not the play | `::teleport`'s tile is written back by the holder's next save (head row, Writes.java:103), within an autosave. A removed item stays in play while its row is gone: it vanishes at the next login, permanently; a slot the holder changes is written back instead |
| IP sanctions (build1) | The next boundary | None. But an order carries a duration from its arrival (`forMs`, StaffOrder.java:43-48), so a message delivered twice (a resync) extends a timed ban |

## 4. The design

### 4.1 What is account-level

The identity's, in every realm:
- **rank**;
- **bans** (in force or ended), the whole account's: there is no realm-scoped ban, in game or in the tools (§8, Q3);
- **mutes** (regular, global, shadow, each with its end), the whole account's likewise;
- **name, former name, former names**;
- **password and salt**, recovery and contact details;
- **socials** (friends, ignores);
- **the account version**;
- **the session** (who holds it, its epoch), which a kick reads.

IP sanctions are the deployment's, by host. Everything else is the character's (§2.4).

**Rank is one per identity** (§8, Q1). The inventory shows no code path that needs a rank per realm: every gate reads
the player's group, and the realms differ only by conf. If a realm of its own moderators is ever wanted, that is a
separate grant, not the rank.

### 4.2 One change path

Every change, wherever it starts (a staff command on any world, `AccountsCli`, the admin API, the importer), is an
**account change**: the subject (an identity, or a host for IP sanctions), the ops (absolute values: rank := 3,
global mute := until, ban := until, unban, rename to N, password := hash, kick), the issuer, and the audit row.

**The transaction**, on the issuing world's account lane (one per world, keyed by identity, so one identity's changes
keep their order, and outages are waited out as saves are):
1. If the change kicks or must reach the holder, the session row `FOR SHARE`: the holder and its epoch. This also
   orders the change against claims, which lock it `FOR UPDATE`.
2. The identity's account row `FOR UPDATE`. This serializes every change of one identity across the deployment.
3. The rules that need stored state, on the locked values: upstream's limits (U Event.java:1037 for a group, the mute
   pre-check's stored `global_mute`) and U165 for a target not online here. A refusal writes nothing and comes back with
   upstream's line.
4. The writes; the version plus one; the staff log row (`staff_logs`, today written apart by `GameLogWriter`).
5. The notification, posted within the transaction (`postWithin`, `docs/backbone.md`, Messaging), so it is on the bus
   exactly when the change commits.

**On the issuing world, when the target is here**, content's upstream path runs unchanged: `setGroupID`, the
mutes (the facade's setters, into the player's `flags`), the kick, the lines. These are the in-play effects, at once, as upstream's. The facade then queues the account
change; it does not wait for it. The player's copy is marked *pending* until the world reads its own notification back.

**When the target is not here**, the account change is queued, and nothing applies here but the indexes. A target
online on another world takes the online path's reply once the change commits; an offline one takes upstream's offline
path (§4.9).

### 4.3 The notification

One bus kind for every account change: build1's `Wire.STAFF`, its body replaced. It goes to `ALL_WORLDS`, so the
sender reads its own back in the bus's order. The body:
- **the subject and the version;**
- **the account snapshot:** everything §4.1 says a world holds a copy of (name, former name, rank, bans in force,
  mutes). The snapshot is whole, so applying it twice, or after a later one, is harmless (§4.6);
- **the effects**, which are not state:
  - `kick(world, epoch)`;
  - for a rename, the identities whose lists changed;
  - for a target online on another world, the lines upstream's online path gives the target (§4.9);
- **times on one clock.** An end is in wall milliseconds, the deployment's clock: a live world's wall clock is the
  host's (`GameClock`, design §2), and in lockstep it is the recorded clock. Every world, and the tools, store and read
  an end as it is, so a 30-minute mute is 30 minutes on every world (§3, Ban and mute times). No end is on the game
  clock, which times only what elapses within one world.

**Every world, at its next tick boundary:**
- **The account index** takes the snapshot when the version is higher than the one it holds. The index becomes the
  world's copy of every identity's account state, followed from boot.
- **The staff index** takes the account fields for an identity *not online here*. For a player online here it keeps
  what upstream's database would show this world, refreshed at that player's saves as today (GameServer.java:826-845).
  This is what keeps one world byte for byte (§5): upstream's stored-value reads of an online player lag its play until
  its save.
- **The holding world** applies the snapshot to its player when the version is higher:
  - the group, as `setGroupID` does: the field, the appearance flag, `socialsChanged`;
  - the user's flags (the mutes, `map_hidden`) into the player's `flags`;
  - the kick when the epoch is the player's (§4.4);
  - the effects' lines.
  A player whose own world has a change in flight (*pending*) takes nothing until its own notification is back, then
  the highest version seen (§4.6).
- **A world on its own** (`OneWorld`, `NoBus`) applies its own change at once and has nobody to tell.

### 4.4 Kicks

A kick has no stored state. It targets the identity's session:
- **On the issuing world**, a target here is unregistered at once, as upstream.
- **Elsewhere,** the change's transaction reads the session row under its share lock: the holder world and the epoch.
  It posts `kick(world, epoch)`, and answers staff with the line upstream gives for an online target. If no world holds
  the session, staff gets upstream's "Invalid name or player is not online".
- **The holder** unregisters its player FORCED only if the player's session epoch is the kick's. A kick delivered twice,
  or after the player hopped or relogged, finds another epoch and does nothing.
- **Any realm:** the session is the identity's, so a kick from realm A reaches the player in realm B. A ban is the
  whole account's, so it kicks wherever the session is held.
- **A ban is a state change with a kick effect, in one transaction.** Either the ban commits first, and a claim after
  it reads the ban and the login is refused; or the claim commits first, and the ban's kick carries the new epoch.

### 4.5 The save never writes account state

By construction, not by version checks:
- The save's head row has no group. The user's flags are no cache keys: they are columns of the user's row
  (`CharacterStore.UserFlags`), and a key of the play's cache named as one (`::setcachekey`) is left out of the cache
  rows a save writes (D-user-flags).
- **The in-play copy is where content reads**: `p.groupId`, and the user's flags in `p.flags`, which the facade's mute
  getters and setters (`getMuteExpires`, `isGlobalMuted`, `setShadowMute`, `setMapHidden`) read and write.
  - The login puts them there from the account snapshot its claim read.
  - The issuing world's command and the notifications change them; nothing else does.
- **Friends and ignores** stay the holder's to write, entry by entry (keyed by the friend's hash) rather than whole
  lists, so a save writes only the entries its player changed. A rename's change to another identity's entry is never
  put back by that identity's world. The rename's notification names the listers, and each world updates its own online
  listers in memory and sends them upstream's update frames (U util/UsernameChange.java:46-71, now on every world, not
  only the renaming one).
- **integrity's link save** writes the same rows as any save, so it writes no account state either. Its deferral of
  "the account's news to the other worlds" (`docs/item-integrity.md` §13, Saving) goes away, because no save carries
  account news any more. The deferred rename stays: upstream renames at the logout's save.
- **SAVED** (`docs/engine-skeleton.md`) loads each stored character offline and digests it. That load reads the
  identity's rank and mutes into the digest's group and cache (`PlayerFields`, the mutes as the cache entries upstream's
  `player_cache` rows are), as upstream's `players` and `player_cache` rows hold them. `saved()` waits for the account lanes as it waits for the saves.

### 4.6 Ordering and idempotence

| Case | What happens |
|---|---|
| A ban from world A and an unban from world B, the target on C or offline | Two transactions on one account row. The commit order decides, as versions v and v+1, and every world ends at the later one. If the ban is later, C kicks at its boundary (the epoch); if the unban is later, C applies the ban (a kick) and then the unban, and the player stays out until it logs in again. Each staff member sees their own command's reply: for a target online on C, once their change commits (§4.9); for an offline target, at once, as upstream's offline path gives it. The staff log shows both, in commit order. The commit order is the click order unless one world's lane is behind (§4.7) |
| A notification delivered twice (a resync after pruning, a world reading its own back, two jars in an upgrade) | The version is not higher: nothing. A kick's epoch is no longer the player's: nothing |
| Out of order | Cannot happen for one identity: the row lock orders the commits, and the bus delivers in commit order (`docs/backbone.md`, Messaging). Receivers check the version anyway |
| The issuing world's own change racing another world's | Its player is *pending*: incoming snapshots for that identity wait until its own comes back, then the highest version applies. No flicker, and the end state is the database's |
| A login racing a change | The claim's statement returns the account snapshot and version under the session lock. A change committed before it is read by it; one committed after it reaches the claiming world's account index, and the join takes the higher version of the two. No account change moves the session epoch any more: epochs are the character's |
| A hop | The old world drops notifications for a player it no longer holds. The new world's claim and account index decide as above |
| A world that boots | It joins the bus first, then loads every identity's snapshot with its version, as the clans' record does (`docs/backbone.md`, Clans). A notification its load already held is passed over by its version |

### 4.7 The database out of reach

| Target | During the outage | After |
|---|---|---|
| Here | In play at once, as upstream (§4.2); the change waits in the lane, in order. A save cannot undo it, since saves no longer write it | Written, then notified. A world that dies first loses it, as it loses its players' unsaved play |
| Elsewhere, other realm, offline | Decided (§8, Q5): the change waits in the lane, and staff is told once that "the database is out of reach: the change is made when it answers" (a line only an outage gives), then the command's reply at the commit. Nothing can happen elsewhere meanwhile: an unreachable database stops the bus and every login, so the whole game is down for anything that is not already in play | Written and notified, in order |

A world stopped during the outage does not wait for it: once its store closes, a change or a rename still waiting
gives up at its next attempt, with an `ALERT` line naming it, as a stop's final saves give up (`docs/item-integrity.md`
§12, F8). It is lost as a world's death loses one, made only if an attempt of it landed with its answer lost.

### 4.8 Realms, imports, the website

- **The rank moves from `characters.group_id` to the identity.** Every reader in §2.4 reads the identity's.
  - `Wire.Account` loses its realm.
  - `PgCharacterStore.accounts()` becomes one list for the deployment.
  - The staff index holds every identity of the deployment, not this realm's characters. Its account fields come from
    the identity. Its character fields (IPs, login date, skill total) are this realm's character's, and for an identity
    with none here, its most recent character's.
  - Every account has a character in every realm whose worlds have booted, made with the account
    (`PgCharacterStore.newCharacters`); a name with no character in this realm (made before its first boot) is still
    found, so `::ban` from realm A of such a player works. An identity made after this world's boot comes by the staff
    order of each of its characters (`CharacterMade`), which every world takes: a world of another realm only where its
    index has no character of the identity yet.
- **Imports:** each import makes a new identity (`docs/backbone.md`, the importer), so the `group` hook's answer (10 by
  default, the user's decision that imported staff are demoted, D-import-staff) becomes the new identity's rank. No two
  realms' source groups ever meet on one identity.
- **The admin API and the tools:**
  - `PUT /v1/accounts/{name}/group` drops `realm`, as do the ban, unban and mute endpoints and the command line's
    `--realm` (§8, Q3).
  - A mute is the identity's, so the loop over each realm's characters (Accounts.java:419-445) goes.
  - Every account-level change stops refusing an online target: the holder applies it.
  - The tools' rename of a player online is parked to its logout, as `::rename`'s is (§4.9); its refusal while a
    lister is online goes, because listers follow in memory (§4.5).
  - The tools run through the same account change, the operator in the Owner's place. They need a session lock only
    for character writes (§4.10).
- **The website** reads and writes accounts only through the admin module (`fastrsc.backbone.admin`), in its own process
  (`docs/deploy.md`, The website) or over the admin API's HTTP, so it follows.
- **Bans and mutes are the whole account's** (§8, Q3). `sanctions` loses its `realm`. The login's read drops its
  `s.realm IS NULL OR s.realm = ?` (PgCharacterStore.java:416-418), and in-game `::ban` no longer writes this realm's
  ban (`banAll`).

### 4.9 What staff and the target see

Decided (§8, Q4): the commands target an account, not a character, and every change goes to the database and then the
notification, so **a target online anywhere is online**. There is one path, and the reply depends only on whether the
target is online:

- **Here:** upstream's online path and lines, byte for byte, at upstream's tick.
- **Offline:** upstream's offline path and lines, byte for byte, at upstream's tick. On a world on its own every target
  not here is offline, so one world is upstream's.
- **Online on another world, of this realm or another** (a deliberate deviation, proposed `D-account-target-elsewhere`;
  upstream's one world gives this target its offline reply):
  - Staff sees the lines upstream's online path gives, once the transaction commits.
  - The target sees, on its own world, the lines the online path gives the target, carried in the notification:
    "<staff> has set your group to …" (U Event.java:1044-1055), the mute's notice, a ban's or a kick's logout.
  - The online path's state applies there too, so a mute sets `shadow_mute` as upstream's online mute does
    (U PlayerModerator.java:293-371).
  - Upstream's limits and U165 are tested on the stored values in the transaction.
  - The staff log row names the player and the character the holding world has at the commit; its tile and IP are
    that world's, so they stay at the columns' defaults, as for no player.
  - This covers the commands upstream has only for an online target (`::setgroup`, `::kick`) and those it also has an
    offline path for (`::ban`, `::banall`, the mutes, `::copypassword`, `::rename` and its kin) alike. The related-IP
    commands (`::banall`, `::muteall`) treat each linked account by where it is.
  - This is the user's case: setrank from realm A's world 1 of a player on realm B's world 2.
- **Which branch:** it is chosen at once from what the world sees: its own players, then the presence other worlds
  replicate (`docs/backbone.md`, Socials across worlds), which is a tick boundary behind at most. The transaction is
  authoritative for the state either way: it reads the session row and applies the change where the session is.
  - A login or logout inside that boundary can give one reply's wording where the other was due, never the wrong
    state.
  - A target the view shows offline keeps upstream's tick even in a deployment.
- **A rename of a player online anywhere** waits for the player's logout, as upstream's waits on its own world
  (U Moderator.java:605-606):
  - The issuing world posts the rename as *parked*. The holder runs it after the player's final save commits, and it
    is then an ordinary account change.
  - A holder with no player at the parked epoch asks the store again, which parks it where the session is now or makes
    it. One parked straight back at the epoch it asked about, a session whose claim's answer was lost or a logout
    still being written, waits five seconds of game time before it is asked again, so the session's release, at the
    holder's next heartbeat that reaches the database (docs/backbone.md), lets it be made once.
  - Staff sees upstream's online line ("will be renamed …").
  - This closes the rename-under-a-player of §3. A world that dies first loses it, as upstream's crash loses a pending
    rename.

### 4.10 Character-state commands on a player elsewhere

Decided (§8, Q6): **upstream's online-here-only behaviour**. Content is unchanged, staff gets upstream's own line
("Invalid name or player is not online"), and no command half-runs on two worlds; staff hops to the player's world.
Two options were set aside:
- A line naming the world ("X is online on world 2"): a deviation for a hint.
- Routing the command to the holding world: content runs on the issuer's world against a facade `Player`, so another
  world would need a proxy issuer, the target's position and state across the bus, and every reply sent back.

**The offline store paths are refused while any world holds the character:**
- Which they are: `::teleport`'s `updatePlayerLocation`, and `::ritem`, `::rbitem`, `::wipeinventory` and
  `::wipebank`'s removals.
- Today they write a character that another world holds (§3). They take the session row instead, as the tools'
  `offline` does (Accounts.java:609-639): written only while no world holds the session, and the epoch moved on.
- A target the world's view shows online elsewhere gets the command's own not-found line at once, for `::teleport`
  "Invalid name or player is not online", as any target not here does, and nothing is written.
- A login inside the view's boundary is caught by the session lock: the write is refused, and the command answers with
  its not-found line at the refusal. `::teleport`'s comes once the store answers; the removals' once the command's own
  removals are answered, before the check that follows them, with no line of success and no staff log row. A removal
  the store made before a refusal stays made.
- On a world on its own no other world can hold the character, but its own claim does between a login's claim and its
  player's join: a write in that window is refused too, where upstream's writes the row the login has read and the
  player's first save writes over (the lead's decision, 2026-11-18: kept). The register row is `D-stored-writes-held`.

### 4.11 Where build1's orders fit, and integrity

| build1 | In this design |
|---|---|
| `StaffOrder.Kick` (a ban's kick, the tools' ban of a player online) | the `kick(world, epoch)` effect of the ban's account change. The epoch makes it idempotent; it reaches the holder in any realm |
| `StaffOrder.CacheLong` (an offline mute binding the holder) | the mute snapshot: the holder writes the keys from it, and now tells the target as upstream's online mute does (§4.9). S11's residue goes, since the holder's save no longer writes the keys |
| `StaffOrder.Renamed`, `Wire.NAME_RETIRED`, `Wire.ACCOUNT` on a rename | the rename's snapshot: the old name leaves, the new one comes, and listers follow, in one message with a version |
| `Wire.ACCOUNT` at every save (PgCharacterStore.java:1691) | gone: a save carries no account news |
| `StaffOrder.CharacterMade` | stays: a character's own news (its IPs, login date, skill total) for the staff index's character fields |
| `StaffOrder.IpSanctioned`, `IpSanctionsCleared`, `IpSanctionsReloaded` | the same envelope with a host as the subject: store first (already), a version per kind that every change of the kind takes as it commits, clears and reloads among them, so they are ordered too (`docs/backbone.md`, Staff orders), and an end on the deployment clock (`until`, game ms, `ip_sanctions.expires_ms`) rather than a duration from arrival, so a second delivery does nothing |
| U165 (`StaffRank.protects` on the staff index) | the same test on the index's identity-wide rank, which notifications keep current, and again in the transaction |
| `SharedBackbone` passing over a kind it does not know | kept: an older jar ignores the new body. The change still holds at the next login, since it is in the database |

integrity owns the save path (joint saves, link saves, `Writes`, `PgCharacterStore`); this design removes fields from
it. build1 owns the bus orders this design replaces. The build lands after both (§7).

### 4.12 What each item needs from the storage (for `docs/schema.md`)

| Item | Owner | Readers | Writes |
|---|---|---|---|
| Rank | identity | the claim (one row with the login's read); every world's boot (every identity); the admin API | rare: staff, tools, the importer, registration |
| Bans | identity, the whole account's (no realm) | the claim; boot; `::check`; the tools | rare; an end needs no write when it passes |
| Mutes (regular, global, shadow) | identity | the claim; boot; `::check`; the pre-check | rare; as bans |
| Name, former name, former names | identity, unique deployment-wide by name and by base-37 hash | everything; the login by name | rare; a rename also touches other identities' friend and ignore entries in the same transaction |
| Password, salt, recovery, contact | identity | the login lane only | rare (the player, staff, tools) |
| Account version | identity | the claim; every notification | every account change |
| Friends, ignores | identity | the holder; the login; presence | the holder's saves, entry by entry; a rename, another identity's entries |
| Session (holder, epoch) | identity | claims; kicks | each claim, release and reap |
| Staff log row | the change | staff, by query | with each change, in its transaction |
| IP sanctions | deployment, by host | every world's filter (boot, notifications) | rare; the filter's own over a limit |
| Character state | (identity, realm) | the holder; the claim; SAVED | the holder's saves; stored-character writes under the session lock |

## 5. What it changes that a player or staff member could observe

**On a single world, nothing**, with one exception below.
- Every in-play effect happens on the issuing world at upstream's tick.
- The staff index keeps upstream's database view of this world's own online players: refreshed at their saves, not at
  their changes.
- That matters because upstream's stored-value reads lag an online player's play until its save, and fastrsc's
  game-thread reads (the pre-check, U165, `queryLoadPlayerData`) read the index.

**The exception:** reads made on the SQL pool's work read the store itself (WorldDatabase.java:453-464, :487-496), which
is now current.
- These are `::check`'s ban and mute columns of each linked account (U PlayerModerator.java:119 onward) and
  `::banall`'s and `::muteall`'s skip on the linked accounts' stored group (U SuperModerator.java:396,
  PlayerModerator.java:560).
- For a linked account online here whose state changed in play since its last save, they show the change where
  upstream shows the old value until that save.
- Decided (§8, Q7): accepted, as a register row (proposed `D-account-state-at-once`). It is staff-only and more
  correct, and no recording reaches it.

**Which replays could move, and why they do not:**
- **`staff-mute`** (`b62470c93-85b8b88-staff`, both worlds) is the one that would move if the index took an online
  player's change at once.
  - `::mute hmuser 10` (online) is followed by `::mute hmuser 5`.
  - The pre-check reads the stored `global_mute` even for an online target (U PlayerModerator.java:479-509,
    F :488-518). Upstream's store does not have the first mute yet, so the second goes through.
  - A current index would answer "hmuser has already been muted and has 9 minutes remaining" and three lines more. The
    index's view of players online here (§4.3) keeps it clean.
- **`staff-rename-group`:**
  - `::setgroup` of a player online is applied in play at once, as upstream; the write is queued, and nothing reads the
    store before the logout.
  - Its `::check hradmin`, and every other recorded `::check`, returns at "was a webclient-only player"
    (U PlayerModerator.java:147, F :151) before any linked account is read: every recorded account logs in from
    127.0.0.1.
  - The `::rename` waits for the logout as upstream's does.
- **`staff-ban`:** bans are already written at once.
- **`staff-kick-jail`, `staff-ip`:** unchanged paths (the kick here, IP sanctions).
- **The `cmd-g*` and `args` explorer chunks:**
  - They set their own group with `::testreset`, which is applied in play at once with the write queued.
  - They name nobody but themselves (`docs/coverage.md`, "Never sent"), so no other account is changed.
  - Their `::check` is webclient-only.
- **SAVED** is unchanged, since everyone is saved and the account lanes are flushed first, and the offline load
  assembles group and mutes (§4.5).
- **`DeploymentReplayTest`'s rows digest** changes with the tables, which the schema branch changes anyway:
  re-recorded there.

**Across worlds and realms, the deliberate changes:**

| Change | Register (proposed) |
|---|---|
| Rank, bans and mutes are the whole account's, in every realm; no realm-scoped ban or mute | `D-account-state` |
| A target online on another world, of any realm, gets the online path's reply at the commit, and its own lines on its world, for every account command (`::setgroup` and `::kick` included); upstream gives such a target its offline reply | `D-account-target-elsewhere` |
| `::check`'s and the related-IP commands' pool reads see an online player's change at once | `D-account-state-at-once` |
| Writes to a stored character are refused while another world holds it | `D-stored-writes-held` |
| A rename of a player online elsewhere waits for its logout | fixes §3 (no row: upstream's rule, on every world) |
| Listers on other worlds follow a rename in memory | upstream's loop, on every world |
| A timed ban or mute lasts its minutes on every world | fixes §3 |
| A change made in play survives a world crash | upstream loses it with the unsaved play; no recording crashes |

## 6. Tests

Two live worlds of one realm and a third of another realm, in one JVM and in two, on embedded Postgres (the fixtures of
`StaffAcrossWorldsLiveTest` and `CrossWorldTest`). Each item is tested at each placement: offline, here, elsewhere,
other realm.

| Test | Checks |
|---|---|
| **setrank across realms** (the user's case) | An admin on realm A's world 1 sets the rank of a player on realm B's world 2. World 2's player has the rank in play at the next boundary: a rank-gated command works, the appearance and every world's presence show it. Every world's account and staff index name it. The row holds it. An autosave and the logout save on world 2 leave it. The next login, anywhere, answers with the new group's code. Then the reverse, a demotion, and an Owner's limits refused on the stored group |
| Rank here | `::setgroup` of a player here: upstream's lines and bytes. The row at once. This world's staff index unchanged until the player's save, so a pre-check-style read matches upstream |
| Bans | Each placement: the login refused in every realm; the holder kicks once, by the epoch; `::ban` from realm A of a name with a character only in realm B; the tools and the API take no realm |
| Replies | For each account command, the target here: upstream's bytes and tick; offline: upstream's offline lines at its tick; online on another world of each realm: the online lines at the commit for staff, and the target's own lines on its world |
| Ban and unban racing | Issued on two worlds in the same tick, both orders forced by holding one lane: every world and the row end at the later commit; the target's world kicks at most once |
| A duplicate notification | The bus message injected twice (`MemoryBus` and `PgBus`): no second kick, no state change. A kick delivered after a relog does nothing |
| Mutes | Each placement: chat refused on the holder at the next boundary, the target told and shadow-muted as upstream's online mute does; global chat refused from the other realm; the pre-check on every world; the holder's saves leave the identity's mute; a lift |
| Rename | Of a player online elsewhere: parked until its logout, then the new name everywhere (indexes, login). Listers online on two other worlds: their lists in memory and their update frames; a lister's save after it keeps the new entry |
| Kick | Here, elsewhere, other realm, nobody online: upstream's lines; a kick during a hop lands on the new world only if the claim came first |
| Password, `::copypassword` | The target online elsewhere: the next login takes the new password, and the holder's saves do not touch it |
| Character store writes | `::teleport` and the four removal commands of a character held elsewhere: refused with the command's not-found line, nothing written, also when the login lands inside the presence's boundary; offline: written, the epoch moved, and a removal command's check reads what its removals left |
| Login and change racing | A change committed between a login's read and its claim, and between the claim and the join: the player joins with the change |
| Outage | Postgres stopped: a change to a player here is in play and written after; for one to a player elsewhere, staff is told once, and it is applied and answered after; the order of two changes kept |
| Clock | Two worlds booted 40 minutes apart in the hour: a 30-minute mute from one ends at the same wall time on the other. The two clocks' tests: two live clocks booted 47 minutes apart read one wall time (`GameClockTest`), a mute's end stored and played on the wall clock (`AccountChangeLiveTest`), an end made on one world the same hour from the other's now (`StaffAcrossWorldsLiveTest`); a mute is read against the wall clock alone (`Mutes.isMuted`) |
| Lockstep | The changes above in lockstep on both buses: the same log on every run (`CrossWorldTest.deterministic_on_either_transport`'s way). `AccountChangesReplayTest`: a group, a mute and its lift, a kick, a ban and its lift, a parked rename, across realms, recorded on each bus and replayed clean, the two buses' recordings the same |
| Replays | The `staff` corpus and every `cmd-g*` and `args` chunk CLEAN on both worlds, SAVED compared |
| Rolling upgrade | A world on the older jar passes over the new body; the change holds at the player's next login there; it drops a parked rename, as a crash would. `AccountCommandsElsewhereLiveTest`, a world booted again as one on an older jar |

## 7. The build plan

Prerequisites: `integrity` and `build1` on `main`, and the `schema` branch's account tables. integrity changes the save
path this removes fields from; build1 brings the bus orders this replaces. Landing after both avoids rebasing either.

| # | Step | Size |
|---|---|---|
| 1 | The account state in the schema (`docs/schema.md`): rank, mutes, version on the identity; no group or mute keys on the character; `sanctions` without a realm; friends and ignores by entry | S here; the schema branch's |
| 2 | The account change: one transaction (session share lock when it kicks, account row lock, rules, writes, version, staff log row, the notification within), an account lane per world that keeps one identity's order and waits out outages | M |
| 3 | The notification: build1's `Wire.STAFF` with the snapshot body; the account index as every identity's copy with versions; the staff index identity-wide with upstream's view of players online here; `Kick`, `CacheLong`, `Renamed`, `NAME_RETIRED` and the save's `ACCOUNT` retired; IP sanctions in the same envelope with ends on the deployment clock | M |
| 4 | The world: the claim returns the snapshot; the join takes the higher version; the in-play copy in `p.groupId` and the cache; the save and its image leave the rank and the mute keys out; the facade's `setGroupID` and mute setters queue the change; the pending rule; ends read as wall time | M to L |
| 5 | Commands: one path for every account command, the branch from the world's view, the online reply at the commit and the target's lines on its world for a target elsewhere (hand edits, `D-account-target-elsewhere`); `::setgroup` and `::kick` across worlds and realms; the offline paths through the change; the parked rename; the listers on every world; U165 on the identity's rank | M |
| 6 | Friends and ignores written by entry | S to M |
| 7 | Stored-character writes (`::teleport`, item removals and wipes) under the session lock, refused while held | S |
| 8 | The tools, the admin API (`openapi.yaml`): no realm on group, ban, unban or mute; the importer's rank; SAVED's offline load | S |
| 9 | Tests (§6), the replays, the register rows and `:deviations:render`, `docs/backbone.md` | M |

Steps 2 to 4 land together, since the save cannot drop the fields before the change path writes them. Steps 5 to 8 can
follow one at a time.

## 8. Decisions (2026-11-17)

Q3 to Q6 are the user's; Q1, Q2, Q7 and Q8 the lead's, on this document's recommendations.

1. **Rank: one per identity, in every realm.** No code path needs a rank per realm. Imports stay demoted: their new
   identity's rank is 10 (D-import-staff).
2. **Mutes are the identity's, in every realm.** Global chat spans realms, so a mute per realm could not hold it.
3. **Bans are the whole account's:** "no need for realm only to be available at all". There is no realm-scoped ban or
   mute anywhere, the tools included. `sanctions` loses its realm, and the tools and the API lose their `realm` on
   ban, unban and mute (§4.8).
4. **One path for the replies:** "The commands target an account, not a character. And in both cases, in our
   implementation, they go to db -> notification, so I don't even know if there has to be a distinction."
   - A target online anywhere gets the online path: its reply to staff once the database confirms, and its lines to
     the target on the target's world.
   - A target here stays upstream's bytes and tick, and an offline target keeps upstream's offline reply at its tick.
   - A target online elsewhere is the registered deviation from upstream's offline reply (`D-account-target-elsewhere`,
     §4.9).
5. **The database out of reach:** the change waits, and staff is told so once. An unreachable database stops the whole
   game beyond what is already in play (§4.7).
6. **Character state on a player elsewhere:** upstream's "Invalid name or player is not online". Writes to a stored
   character are refused while any world holds it (§4.10, `D-stored-writes-held`).
7. **`::check`'s and the related-IP commands' pool reads** see an online player's change at once: accepted, as a
   register row (`D-account-state-at-once`, §5).
8. **The staff index covers every identity of the deployment,** with this realm's character fields, else the most
   recent character's (§4.8).
