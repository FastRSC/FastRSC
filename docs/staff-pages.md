# The staff pages

The website's staff surface (`/staff`): milestone 1 of the staff tooling proposal, look it up, live, read only (§2, §3);
milestone 2, acting on a player: ranks, bans and mutes (§4), each with the effect the game's own command has.

## 1. What exists

- **One web JVM** (`web`, `docs/deploy.md` The website): the map, the site, the logins (`WebSessions`), the admin module
  in process. fastrsc runs without it.
- **Rules** (`fastrsc.server.staff.StaffRules`): a capability's least group on upstream's staff chain, moved per
  deployment by a `staff_rules` row (V7). The admin module, the map and every world read the same rows. They are who
  may act in the game too: each sanction command asks its button's capability (`docs/deploy.md`, D-staff-rules-in-game),
  and a world's `staff_command_<name>` switch only takes the command out of the game.
- **Reads** (`fastrsc.backbone.admin.StaffReads`): each takes the `StaffActor` its session resolved to
  (`Accounts.staffActor`), refuses below its capability, passes every address and private message through `StaffView`,
  and writes one `staff_actions` row (`staff_read`: the read, its arguments, its counts, the session, the address)
  before it answers, a refusal included.
- **Records:** `staff_actions` (issuer and target by account and by user, V13), `game_session_log` and `login_refusals`
  (V6), `users` (rank, ban, mutes, V13).
- **Routes:** `StaffGuard` on `/api/staff/**` (503 `database_unavailable`, 401 with no session, `no-store`);
  `UserAdminEndpoints` (`/api/staff/users…`, Admin: find, look, link, unlink, online limit);
  `staff-api.yaml`, the contract.
- **In game:** every staff command writes a `staff_command` row and posts its Discord line (`StaffAudit`,
  `D-staff-audit`); IPs in a command's answer by the same rules (`D-staff-ips`).

## 2. What M1 adds

The pages are routes of the site's app (`web/frontend/src/home`), in the site's top bar, the staff code in a chunk of its
own (`src/staff/`) loaded only on `/staff`. Staff sign in as everyone does.

| Route | Page |
| --- | --- |
| `/staff` | the characters, the address moved to `/staff/characters` with its query kept (`/staff?q=` the list filtered) |
| `/staff/p/<account>`, `/staff/u/<handle>` | the player: the user's header, its accounts' characters in one realm at a time (`?realm=<key>`, the first realm's while none is named; the realm switch on the Accounts card), Activity and Sessions, every realm's |
| `/staff/characters?realm=<key>` | a realm's characters (the first realm's while none is named), newest made first, 100 a page and More; each its account (to its player page in this realm), its user's label (to `/staff/u/<handle>`) and handle, rank, combat level, made, last login, world while online, and its last address for those holding `see_private`; `&q=` the start of an account's name or a former name (that name shown beside the account), or for those holding `see_private` an address the account was made from or one of its characters last logged in from |
| `/staff/logins` | every user's provider logins, newest linked first, 100 a page and More: provider, display name and username, user, linked, last used; `?q=` the start of a username, a display name or the user's label |
| `/staff/audit` | the staff rows |

A "Staff" link in the top bar, for a session whose group holds any capability (`/api/me`'s `session.staff`, with
`session.capabilities`). A page hides what its viewer cannot read; the reads refuse it anyway.

## 3. The API

Every route is a GET under `/api/staff`, `no-store`, one `staff_read` row per call. Errors `{"error", "message"}`: 400
`rules`, 401 `unauthorized`, 403 `forbidden`, 404 `not_found`, 503 `database_unavailable`. A route that names a user
or an account tests the session, then the capability, and only then looks the name up: a caller below the capability is
answered 403 alike whether or not the name exists, and a caller holding it who names none has a staff row of that too
(the user routes' `user_lookup`, the reads' `staff_read` with `error` `not_found`), the handle asked kept as `by_handle`.

| Route | Capability (default least group) | Answer |
| --- | --- | --- |
| `players?account=` or `?user=` | `account` (Player Mod) | the user: rank, ban and mute ends, created, online limit, logins (provider and name); each account: created, former names, its character in each realm: levels, quest points, online world or last seen, last world; the tile with `character` (Mod), addresses with `see_private` (Admin) |
| `players/activity?user=&cursor=` | `history` (Player Mod) | the staff rows about the user or any of its accounts, lookups left out |
| `players/sessions?user=&cursor=` | `sessions` (Mod) | the user's `game_session_log`; address, port and client id with `see_private` |
| `actions?issuer&account&action&from&to&cursor` | `audit_own` (Player Mod), `audit_all` (Admin) | staff rows; below `audit_all` only the caller's own, and another issuer refused |
| `accounts/{name}/characters/{realm}` | `character` (Mod) | the stored character |
| `characters?realm=&q=&cursor=` | `search` (Player Mod) | the realm's characters, newest made first (their accounts' `created_ws`, then the account): account, user (handle, label, rank), combat level, made, last login, online world; the last address with `see_private`; the former name `q` matched where the account's own name does not start with it. `q` matches an account by the start of its name or of a former name (`account_former_names`), and with `see_private` by an address (`ClientAddresses.canonical`, any form) its `creation_ip` or any of its characters' `last_ip` is. Each page walks `accounts_created` back from the cursor, each account's character in the realm by `characters (account_id, realm)`; a filter's accounts are found first, and up to 1,000 of them have their characters read by `characters (account_id, realm)` and sorted, more walked as the unfiltered list. A `last_ip` match reads every character: no index holds it, so a login's save stays a heap-only update (`docs/schema.md`) |
| `logins?q=&cursor=` | `search` (Player Mod) | every `user_logins` row, newest linked first: provider, username, display name, user (handle, label), linked, last used; never the provider's subject. `q` matches the start of the username, the display name or the user's label |

`logs`, `reports` and `reports/{id}` are in the contract for P2 and P3 and not served yet (`x-built: false`).

**IPs and private messages** are one threshold, `see_private`, Admin by default, web and in game alike: one
`staff_rules` row moves it (`docs/deploy.md`; V17 merged the two rows before it, the stricter kept).

**The worlds strip** is the site's world list (`/api/worlds`, the public feed the play page polls): each world live
with its players, or down. It is no player's data, so it is no staff read and writes no row.

## 4. Acting (M2)

### Ranks

- **`PUT /api/staff/users/{handle}/rank`** `{"rank": <group id>}`: `manage_ranks` (Admin). `Users.setRank` refuses, as
  `::setgroup` does (Event.java:1037-1042), unless the staff member's group is below (senior to) both the group given
  and the user's own: never their own rank or above, never their own user. The change goes through
  `AccountRows.changeUser` (every account's version moved on, a `setgroup` staff row by the staff member's user, every
  world told). The player page's header has the rank as a choice of the groups the viewer may give, for those who hold
  it.
- **Discord:** a change made on the website is posted to the staff commands' webhook its realms' confs name
  (`want_discord_staff_commands`, `discord_staff_commands_webhook_url`; `StaffPosts`), upstream's staff line with
  `[Website]` as its world. Lookups never post. The game's own posting is unchanged, but for every staff post, the
  game's and the website's, carrying `"allowed_mentions": {"parse": []}`, so what staff typed pings no one on Discord
  (D-staff-posts-ping-no-one).
- The audit finds a row by its issuer's user, so a change made on the website is found by the staff member's account
  name too.

### Bans and mutes

A ban or a mute is the user's (D-user-state): every account of theirs, in every realm. The website's has the effect the
game's command has on a target online on another world (`docs/account-changes.md` §4.9): one transaction
(`AccountRows.sanctionUser`) reads every account's session under a share lock, locks the user, tests the rules on the
stored values, writes the user's state, moves every account's version on with a staff row each (by the staff member's
user, about the user), and tells every world; the world holding a character takes the change into its play at its next
tick boundary. An account with no session row is given one before the read, as a claim gives it, so a first login's
claim waits on the change and reads the account after it.

- **Lengths:** the capability is tested first, before the user and the length. A length past ten years
  (`Users.FOR_GOOD_PAST`) is for good, with what for good needs (a reason, step-up for a ban, the ranks' limits); an end
  that overflows is refused.
- **Reach** (`SanctionReach`, D-sanction-reach): below a kind's limits (a ban's and a mute's below Moderator, an IP
  ban's and IP mute's below Admin) a sanction stored for good, or past what the staff member may give, is neither lifted
  nor shortened by them: 409 `in_force`, "Wren has a longer mute in force." One within their reach is changed as the
  command changes it. The game's `::ban`, `::unban`, `::mute`, `::unmute`, `::gmute`, `::ungmute`, `::ipban` and
  `::ipmute` call the same rule, `::muteall`/`::unmuteall` refuse it for the player named and skip a related account so
  held; a target not online on the staff member's world, and a host, is read in the store, off the game thread: the
  command is answered once the store answers, and refused ("The database is out of reach: nothing was changed.") when
  it fails. As it finishes the target is tested again on the world's own view, so a sanction taken meanwhile counts, and
  a world's sanction commands take their turns one at a time, in the order issued. A reload of the IP lists (`::syncipbans`, `::syncipmutes`) keeps the timed holds, and a host made for good
  while held for a while is listed, so the reload holds it too. The rank test of a target, staff of the staff member's rank or
  above, is one function for both (`SanctionReach.protects`).

- **`PUT /api/staff/users/{handle}/ban`** `{"minutes", "reason"}`: `ban` (Moderator, as `::ban`). `Users.ban`: -1 for good,
  0 lifts, else minutes; `::ban`'s rules (Moderator.java:1199-1249): never one's own user, a staff rank at or above one's
  own refused on its stored rank (U165), and below Moderator (where `staff_rules` gives it the capability) no lift, none
  for good and none past a week, nor one they could not give shortened (Reach). A ban for good needs a reason. Every character of the
  user's online is kicked where it plays; a lift kicks no one (U43). A ban also revokes the user's login tokens (V15's trigger). Answers `{user, bannedUntil, online}`.
- **`PUT /api/staff/users/{handle}/mute`** `{"minutes", "global", "shadow", "reason", "force"}`: `mute` (Player Moderator, as
  `::mute`). `Users.mute`: `::mute`'s, or with `global` `::gmute`'s (PlayerModerator.java:397-509): never one's own
  user, the rank test (U165), below Moderator none for good and none past a week. A mute shorter than the stored global
  mute is refused, 409 `in_force` with upstream's line ("… has already been muted and has 9 minutes remaining"), until
  asked again with `force`, as `::mute … f` overwrites it; one they could not give stays, forced or not (Reach). While a
  world holds any of the user's accounts, the online
  path (:317-343): the keys set, a lift's end now, `shadow_mute` set by a mute, and each character online told
  upstream's line unless `shadow`. Otherwise the offline path (:299-316): the keys upserted keeping their type, a lift's
  0. Answers `{user, muteExpires | globalMute, online}`.
- **The staff row** (`ban`, `unban`, `mute`) holds the minutes, a ban's end, a mute's `global` and `shadow`, the reason,
  the session and the address. **Discord** gets upstream's staff log line of the command (GameDatabase.java:471-475, the
  player named once as U112 names it; PlayerModerator.java:349-360), its doubled spaces gone and the reason after it,
  a ban's too: "Wren was banned by Kestrel for 60 minutes. Reason: spam", "Wren was given a 60 minute global chat
  mute. Reason: caps".
- **The user's own page** shows a ban in force with its end and, for a ban given on the website, its reason (the
  staff row's that set the ban's end, `Users.User.banReason`).
- **The page:** the header's sanctions each have Lift for those who may lift them (a ban from Moderator up; a regular
  mute lifts the global mute with it). Below them, for those holding `ban` or `mute` over a user below their rank: a
  length (1 hour, 1 day, 1 week, and from Moderator up 30 days, for good, and Custom, a number of minutes typed), a
  reason, Shadow (the mute's player not told, `::mute`'s third argument, PlayerModerator.java:454-464), and Mute, Global
  mute and Ban as held. Nothing is given until a length is chosen, nor a ban for good without a reason. Anything for
  good is given only when its button, now Confirm, is pressed again. A mute refused as `in_force` shows upstream's line,
  and the button pressed again, now Overwrite, forces it.

### Related users

`::banall` and `::muteall` act on every player related to one by address. On the website they act on users, as every
ban and mute does (D-user-state).

- **`PUT /api/staff/users/{handle}/ban-related`** `{"minutes", "reason"}`: `ban_related` (Super Moderator, as `::banall`,
  SuperModerator.java:36-38, :62-65). `Users.banRelated` (:310-482): below Super Moderator (where `staff_rules` gives it
  the capability) no lift, none for good and none past a day. The user's characters, in every realm, give the addresses:
  each its login and creation IPs without a port, a local one standing for the other, none where it was made from
  127.0.0.1 and logged in from there or never (:355-376). A user with none is webclient-only: no one is banned
  (:360-369). Otherwise every user one of whose characters has one of them for its login or creation IP, exactly, where
  upstream's is `LIKE '%ip%'` (MySqlGameDatabase.java:2394-2435), the user named among them; an address that names no host
  (0.0.0.0, the tools' creation IP; `::`) or does not read is never one, nor under `public_clients_only` one not public, for
  `::banall` and `::muteall` too (D-related-addresses), is banned as `Users.ban` bans,
  each in a transaction of its own, unless they are the staff member's own user or staff of their rank or above (where
  `::banall` passes over only a rank above, :396-399, and so bans its issuer and their equals) or their ban already
  covers this one (:400-404, :271-283). The staff rows name the user related to (`related_to`). A ban for good needs a reason
  and step-up.
- **`PUT /api/staff/users/{handle}/mute-related`** `{"minutes", "shadow", "reason", "force"}`: `mute` (as `::muteall`,
  PlayerModerator.java:61-64). `Users.muteRelated` (:397-700): a regular mute with `Users.mute`'s rules and its test of a
  longer mute in force on the user named alone. A webclient-only user is muted alone (:530-540). Otherwise the related
  users, as above: the staff member's own user and staff of their rank or above passed over (`::muteall` passes over
  a rank above, :560-563); one online passed over whose mute already covers
  this one (:576-588), one offline whose stored mute does, or for a lift who has none stored (:600-618), and one whose
  mute the staff member could not give (Reach, `longer`); the rest muted as `Users.mute` mutes, their characters online
  told unless `shadow`.
- **Preview, then confirm:** `"preview": true` changes and posts nothing and answers who it would change (`users`, their
  handles), its line saying "will be". The change itself carries `"users"`, the handles that preview answered, and is
  refused without either, and past 1,000 handles (`Users.MAX_CONFIRMED`): it acts only on those of them related still,
  and reports the rest, `gone` (previewed, related no longer, by handle alone, so no label is read for a handle the
  request names) and `unpreviewed`
  (related now, not previewed, left alone), beside those passed over.
- Both answer `{user, users, affected, skipped, staff, longer, gone, unpreviewed, preview, message}`, `message` upstream's line to the staff member ("2 user(s)
  related to Wren have been banned for 60 minutes. (1 skipped) (1 staff skipped)", "Wren was a webclient-only player.").
  **Discord** gets upstream's staff log line (SuperModerator.java:424-427, PlayerModerator.java:669-673), users for
  accounts, the length on a mute's too, and the reason: "banned 2 user(s) related to Wren for 60 minutes. Affected: Wren,
  Rex | Skipped already banned: Owl | Skipped staff: Heron | Reason: spam".
- **The page:** Related in the sanction form, for those who hold `mute` or `ban_related`: Mute and Ban then act on the
  related users, Global mute is gone (`::muteall` has none), and Lift joins the lengths. The first press previews: the
  line and the users it would change show under the form, and the button, now Confirm, applies it to those users. The
  answer's line and the users changed show under the form.

### IP bans and mutes

The deployment's IP bans and IP mutes are every world's (`ip_sanctions`, D-ip-sanctions-shared). The website reads and
changes them as `::viewipbans`, `::ipban`, `::viewipmutes` and `::ipmute` do (SuperModerator.java:483-700), for those
holding `ip_sanctions` (Super Moderator, :36-38).

- **`GET /api/staff/ips`**: `{bans, mutes}`, each `[{host, until}]` held now, in host order, `until` -1 for good. A
  host is an address: below `see_private` it is null, so a host found by an account's name is not shown here either, as
  the game's `::viewipbans` and `::viewipmutes` leave each address out below that rank (D-staff-ips). A staff read with its staff
  row. The page shows a hidden host as a dash.
- **`PUT /api/staff/ips/ban`** and **`/mute`** `{"target", "minutes", "reason"}`: `IpBans.set`. `target` is an IP
  address, or an account's name standing for the address its most recent character last logged in from, or was made
  from, as `resolveIpFromUsername` chooses (:287-309); no such account and a webclient-only one are refused with
  upstream's lines. Below Admin (where `staff_rules` gives the capability) no lift, none for good and none past a day
  (:540-553, :644-655), nor a host held past their reach shortened (Reach). An account at or above the staff member's rank is refused on
  its stored rank, online or not (:555-558, :657-660, which test one online), and 127.0.0.1 is never held, nor an
  address that names no host, nor under `public_clients_only` one not public (D-related-addresses). A host is held by
  its key, an IPv6 address by its /56, in any form it is typed (D-ipv6-sanction-prefix), and a mute's lift lifts the
  mutes of the accounts last logged in from any /64 of it. A ban for
  good needs step-up. The store changes as a world's command changes it (`IpSanctions.set`: the kind's version, the
  list kept for good under the world's two tests, the end in wall ms), every world takes the order, and an `ipban` or
  `ipmute` staff row is written. A ban kicks the account named where it plays (:561-575). A mute's lift lifts the mutes
  of the accounts last logged in from the host (`unmutePlayersByLoginIp`, :669), and each world lifts its players
  online from it (U109). Answers `{host, until, account, message}`, `message` upstream's line ("IP 10.0.0.1 has been
  banned for 60 minutes.", its doubled space gone), which **Discord** gets too, with the reason. An address found by an
  account's name is shown only to those holding `see_private`: to others `host` is null and the line names "Wren's last
  address". The staff row keeps it as `ip`, which the audit hides from them too.
- **The page** (`/staff/ips`, IPs in the staff links for those who hold it): an IP or account, a length (1 hour and 1
  day; from Admin up 1 week, 30 days and for good; Custom), a reason, Mute IP and Ban IP, anything for good confirmed by a
  second press; then the IP bans and the IP mutes held, each with its end and, for Admins, Lift.

### Kick

- **`POST /api/staff/users/{handle}/kick`** `{}`: `kick` (Moderator, as `::kick`, Moderator.java:49-51, :76). `Users.kick`:
  every character of the user's online kicked where it plays, unregistered again a second later should it still be there
  (Moderator.java:1032-1070), through `AccountRows.sanctionUser` as a ban is, a `kick` staff row each. No rank test and
  one's own user too, as `::kick` has none (:1042-1051). **Discord** gets upstream's staff log line, "Wren has been kicked
  by Kestrel" (:1052-1054). Answers `{user, online}`.
- **The page:** Kick in the header, for those who hold it, while any of the user's characters is online.

### Step-up

A rank change, a login linked or unlinked, and a ban or IP ban for good need the staff member's session to have been
started by a provider's sign-in (Discord) within the last 10 minutes (`Users.STEP_UP_MS`). Otherwise the
change is refused, 403 `step_up`, "sign in again to do this", and the page shows the providers' sign-in buttons, back to
the same page. A fresh sign-in starts a new session (`OAuthEndpoints.callback`), so the proof is its start. The capability is tested first: one without it is told 403 `forbidden`.

## 5. Later

- **P2** log search and live tail, **P3** reports: `StaffReads.logs`, `reports`, `report` exist; their routes and pages
  are next.
