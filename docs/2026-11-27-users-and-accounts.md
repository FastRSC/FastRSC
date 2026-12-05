# Users, logins, accounts and characters (2026-11-27)

The user's design for letting people sign up and own many characters, and what is built of it (branch `web-accounts`):
the schema, the account-change rules extended to users, the website's API and the operator's and staff's tools. The
website's pages are designed apart and call this API. Today's schema is `docs/schema.md` §2.2; the operator's steps
are `docs/deploy.md`, "Users and Discord"; account changes are `docs/account-changes.md`.

## The layers

```
user ──< login            (how a person signs in to the website: Discord)
user ──< account          (a globally unique name; what a game client logs in as)
account ──< character     (one per realm, made with the account: the characters table)
```

- **User** (`users`): the person. Holds the staff rank, the ban, the mutes, the **game password** (one per user: a game
  client logs in with an account's name and the owning user's game password), and the online limit. Its `label`
  is what staff call it (the first sign-in's Discord display name, a registration's account name, or the operator's
  choice): not unique, never a credential.
- **Login** (`user_logins`): one provider's subject (Discord's user id) and the names and avatar the provider last gave,
  when it was linked and last used. One login per provider per user; a subject is one user's.
- **Account** (`accounts`, gains `user_id`): a name unique across the deployment, by name and by base-37 hash, owned by
  one user. Creating one claims the name in every realm. It keeps its name, former names, socials and version.
- **Character** (`characters`): one per account per realm, made with the account in every realm as that realm's
  registration makes it (never logged in, so its first login opens the appearance screen and gives the starter items);
  a realm's first boot makes it for every account made before (V14, `realms.new_*`). There is no account without a
  character.

## Decisions

The user's, 2026-11-27:

- **Names are globally unique**, one per account, the same name in every realm.
- **Bans and mutes are the user's**, person-level only: a ban covers every account the user owns. No account-level bans.
- **Rank (staff) is the user's.**
- **Creating accounts may require a linked login** (Discord): a policy switch (`signup_policy.accounts_need_login`, on).
- **The allowance counts accounts**, as policy data, easy to change (since 2026-12-01: characters logged in at once, below).

The user's, 2026-11-30, for the playtest:

1. **Sign-up is open to everyone.**
2. **No email, ever.** The website's login is social only: **Discord** now, another OAuth provider a config entry later.
   No website passwords. Recovery goes through an admin, who can unlink or relink a user's Discord. No Keycloak.
3. **The allowance:** a global default of 100 accounts per user, held as policy data, overridable per user by an admin
   (since 2026-12-01 the online limit, below).
4. **The game protocol is unchanged.** A game client logs in with an account's name and its user's game password,
   bcrypt as before; the login cache (`VerifiedPasswords`) keeps working: it is keyed by the stored hash, so a new
   password is a miss.

The user's, 2026-12-01:

1. **The limit is how many characters a user has logged in at once, not how many they own**: at most N over every
   world of every realm, N the same machinery (the policy's default, 100, an admin's override per user).
2. **Making accounts is rate-limited instead**: a bursty bucket per user, 100 to start, one back every 10 minutes (both
   policy settings), kept in the database so a restart does not refill it. No cap on how many a user owns.
3. **The Rules' Bots rule is "Welcome. You may play 100 bots concurrently."**, the number the live default from the
   API; the FAQ's "How many characters can I play?" is the same number.

The user's, 2026-12-02:

1. **Sign-up may need an invite code** (`site.invite_codes`), so the site can be shown without strangers making users.
   Unset or empty, sign-up is open as before; a user made before signs in as ever; the public pages stay open.

Taken while building (each the lead's; the user may revisit):

- **The online limit is a default plus an admin's override** (`signup_policy.default_online_limit`,
  `users.online_limit`), not grants. Grants (donations, events) can come later as rows summed onto the default; nothing
  reads them yet.
- **Spring Security is not used**: the site's sessions are its own (`website_sessions`, `StaffAuth`), and Spring
  Security's filter chain would wrap every route, the map's socket included. The website runs the authorization-code
  grant itself (`fastrsc.web.OAuth`, about 200 lines): state, PKCE S256, the client secret by HTTP Basic, `identify`.
- **A first sign-in makes the user**; a later one of the same subject finds it and brings its names up to date. While
  `site.invite_codes` names any, a first sign-in makes none by itself: the website holds who the provider proved for
  that browser (bound by the sign-in's binding cookie, ten minutes, in memory) and asks the code once, after Discord, on
  `/login?login=invite`; the right code makes the user and signs in, a wrong one makes nothing ("Wrong code"), and five
  wrong ones give the held sign-in up. Codes are reusable. Every other way a user is made (`UsersCli`, `AccountsCli`,
  the admin API, imports) is the operator's and takes none; the launcher's `/launcher` and `/link` pages sign in through
  the same callback. The game client's own registration (`want_packet_register`) makes a user per account and asks no
  code: a realm's conf turns it off.
- **A user may not link a second provider login themself**: an admin links one (`UsersCli link`, the staff route). A
  person's own linking would need a proof stronger than a session cookie, and only Discord is offered.
- **The website signs in with a provider alone.** The game password is upstream's: the world's own login, its
  registration and its in-game change keep and check it, and the operator's `AccountsCli create` and `password` set it
  for test accounts. No page of the website sets or shows it; a client the website starts logs in with a login token.
- **Former names are kept**: a new account may not take any account's former name, which a login by it still finds.
- **The accounts made before users** (the stress and demo bots, the operator's test accounts) are each a user of their
  own (V13), labelled by the account's name, with the account's rank, ban, mutes, `map_hidden`, password and legacy
  salt: nothing merged, so every one logs in and plays as before. The operator links their Discord to their own staff
  account's user and gathers their other accounts under it with `UsersCli give`.
- **A user owning one account changes as that account did**: registration, imports and `AccountsCli create` make a user
  per account, so every recorded account, and every account a game client registers, behaves as before.

## What is built

**Schema** (`V13__users.sql`, `docs/schema.md` §2.2): `users`, `user_logins`, `signup_policy`, `accounts.user_id`; the
rank, the ban's end, the account-level cache keys (the mutes, `map_hidden`; columns of their own since V23) and the password and legacy salt moved from
`accounts` to `users`; `website_sessions` is the user's (`user_id`, and `login_id`, the provider's login it signed in
with, so an unlink ends it); `staff_actions` names the issuing user and a user it is
about (`issuer_user_id`, `user_id`); the login history's `user_id` is filled.

**Account changes** (`AccountRows.change`, `docs/account-changes.md`): every change of the rank, a ban, a mute or the
password of any account is the user's. The transaction reads the sessions it needs under a share lock (the named
account's, and every account of the user's when a ban kicks), locks the user's row and then its accounts' rows in id
order, writes the user's state, moves every one of its accounts' versions on, writes a staff row for each and posts a
notification for each: the named account's with the command's kick and lines, the others' kicked by a ban alone. Every
world applies each as before. A mute or its lift tells each of the user's other characters online the online path's line
too, the named account offline or not, unless it is a shadow mute (`CharacterStore.tellOtherCharacters`; the website's
tells each character it holds). An account moved to another user brings its sanctions, the user keeping the stricter of
each (`AccountRows.moveAccount`; D-user-state). Creating an account under a user and moving an account between users lock the user's
row first, so the order is one. A game player's own password change (`changePassword`) sets the user's. A deliberate
deviation (D-user-state): a person owning several accounts, which upstream has not.

**The website** (`web`): the routes below, a rate limit on them by client address (`RateLimit`: 120 requests a minute,
20 of them writes; `site.rate_limit_*`), the same CSRF guard as every write (`WriteGuard`: JSON only, the site's own
Origin), and every answer `no-store`.

**Staff** (`StaffRules.Capability.USERS`, Admin unless `staff_rules` moves it): find, look, link, unlink, set the
online limit; each call a `staff_actions` row with the staff member's user, session and address, lookups included
(`user_lookup`). A login linked or unlinked is refused for a user whose rank is the staff member's or above (a staff
rank other than a player's), as a staff command refuses its target: an Admin cannot take an Owner's or another Admin's
user; the operator's tools can. A login linked or unlinked, as a rank change and a ban for good, need the staff member's provider sign-in within 10 minutes (docs/staff-pages.md,
Step-up).

**The operator's tools**: `UsersCli` (`show`, `new`, `link`, `unlink`, `group`, `online-limit`, `give` (`--last` for a
signed-in user's last account), `delete-user`, `policy`, `session`) and `AccountsCli` (`create --user`, and `password` for a test account's game password).

**Operator sessions** (`UsersCli session <user> [--hours <n>]`, `V24__operator_sessions.sql`): an ordinary website session
of the user, minted on the box with no sign-in, for checks and bots. Its cookie's value is printed once, the last line
of standard output, and is never logged (what it is and until when goes to standard error). It holds an hour unless `--hours`
asks for longer, at most 24, however it is used; the website's own idle and longest lengths apply too. It signs in with
none of the user's logins (`login_id` null), shows on their Sessions card as the operator's (`via` `operator`), is
revoked there, by "log out everywhere" or by a ban as any other, and its mint is a `staff_actions` row
(`operator_session`, issuer `operator`, the user, the session's id). Nothing else mints one: no route and no setting, so
the only way in is a shell on the box. From it, with the cookie in `C` (the site's `map.session_cookie`, `fastrsc_session`
on ours; a write carries JSON):

- **A play token**, the browser client's, for one character and one world: `curl -s -b "fastrsc_session=$C" -H
  'Content-Type: application/json' -d '{"world": 1, "character": "<account>"}' https://<site>/api/play/token` answers
  `{"account", "token"}`; the token signs in the world's link in HELLO (docs/bot-transport.md §12.2) and opens that
  character alone, for 2 minutes unused and 15 after each logout.
- **A launcher or runner session**, every character of the user's in every realm: ask a device code (`POST
  /api/launcher/device` `{"label": "check", "kind": "runner"}`, no cookie), approve its `userCode` with the cookie (`POST
  /api/launcher/link` `{"userCode": "<code>", "approve": true}`), then poll `POST /api/launcher/token` `{"deviceCode":
  "<code>"}` for `{"token", ...}`, the session token a bot link's HELLO takes (`-Dstress.tokens`, the launcher's sign-in).
  It outlives the operator's session (90 days unused) and is revoked on the Sessions card as the launcher's are.

**The online limit** (`V16__online_limit.sql`; a deliberate deviation, D-online-limit): a user may have at most their
limit's characters logged in at once, over every world of every realm, the policy's `default_online_limit` (100) unless
an admin sets theirs (`users.online_limit`). Staff, a rank before the Player Moderator group's, have no limit.

- It is checked at the session claim (`PgCharacterStore.quickClaim`, `fullClaim`), the login's last step after the
  password and every upstream test, in the claim's own statement or transaction, so it costs a login no extra round
  trip: `online_admits(account, expiry)` takes a per-user advisory lock (held to the claim's commit), then counts the
  user's other accounts' sessions held by a live world instance (up, heartbeat younger than the expiry). The function
  is `VOLATILE`, so its count takes a snapshot of its own after the lock and sees every claim committed before it: two
  logins of one user's accounts at the same instant, on any worlds of any realms, count one after the other, and never
  both pass at N-1. Every claim takes the session row's lock first, then the user's.
- A login over the limit is answered 6, the per-IP refusal's code, which every client shows as "You may only use 1
  character at once." (Client_Base `mudclient.java:14916-14918`, mudclient177's `loginResponses[18]`); a client below
  93 shows it as 4, "already logged in" (`Logins.retroCode`). Nothing is claimed or written, and nothing is left to settle.
- A character counts once: its own account's session is never counted against it, so a reconnect, a relogin and the
  browser client's token login (D-browser-link) are each the one character. Sessions are one per account, so every
  path into the game (the password, a login token, later the bot transport's) counts the same.
- A crashed world's sessions count none once its heartbeat is stale (the same freshness a claim's holder test uses),
  before any heartbeat reaps it; a world that stops or reboots frees its sessions (`Deployment.down`). A logout frees a
  place when its final save's release commits.
- Every login under the limit runs as before; every recorded account is a user of its own, so no replay meets it.

**Making accounts** (`Users.createAccount`, the website's `POST /api/accounts` and `/welcome`'s first character): a
bucket per user, `signup_policy.create_burst` (100) at once, then one back each `create_refill_seconds` (600). The user's
row keeps when the bucket is full again (`users.create_bucket_full_ms`), read and moved on under the user's row lock,
so two creates at once never take its last together and a restart leaves it as it was; a create refused for its name
takes nothing. An empty bucket answers 429 `rate_limited` with `Retry-After` and `nextMs`; `/api/me` gives
`nextCreateMs`, and the Create line says "Next in 9 min". The operator's tools (`AccountsCli create`, `UsersCli`, the admin
API) make accounts outside it, as does the game client's own registration, which makes a user of its own per account.
Nothing caps how many accounts a user owns: the bucket bounds it at 144 a day, and none is added as a backstop.

**Login tokens** (`V15__login_tokens.sql`, the browser kind of `docs/bot-transport.md` §4's tokens): the website logs
its signed-in user's browser client in as one of their characters without the game password ever reaching the browser.
The Play now frame, given `character=<account name>` (the world's realm the character's), asks `POST /api/play/token` for a token and hands the client the character's
account name and the token as its login; the client signs the world's bot link in with the token, once, in its HELLO,
and logs in over it with no password (`docs/bot-transport.md` §12.9, D-browser-link). A token logs in there alone: a
socket's login takes a password of a token's shape as a password, as upstream's does.

- A token is 20 characters of `[A-Za-z0-9]` from `SecureRandom` (119 bits): the clients send the password as one block
  of 20 characters, every other character as `_` (LoginPacketHandler.java:486-494). A row keeps its SHA-256 alone, its
  kind (`browser`), account, user, realm, the website session that minted it, and its times by the database's clock.
- A link's channel's login, which carries its link's token in the password's place, looks it up in its one read of
  the account (`PgCharacterStore`'s `READ`, no extra round trip): a token of that account, still its user's, for that
  realm, not expired, opens it with no bcrypt, and one that opens nothing is a wrong password (3), OPENED's NOT_YOURS.
  Every other test, and every answer, is the login's as ever. A socket's login never looks a token up.
- It opens logins for 2 minutes after it is minted (`site.play_token_unused_seconds`), and for 15 minutes after each
  login it opened is claimed and after that login's logout (`site.play_token_idle_seconds`): the client logs in again
  with the credentials it holds after a lost connection (mudclient.java:15054-15068), and a frame loaded again mints a
  fresh token. After a logout the client asks the frame for a new one (`OPENRSC.relogin`), which mints it the same way;
  signed out of the website, the frame sends the page to the sign-in, which comes back to it. At most 10 are minted a
  minute of a user (`site.play_tokens_per_minute`).
- Revoked by the end of the website session that minted it (a logout, an expiry, an unlink of its login: the row's
  `ON DELETE CASCADE`), by a logout (the user's browser tokens) and "log out everywhere"
  (every token of the user), and by any write of the user's game password or a ban (a trigger on `users`, whoever
  writes it). A logout, a session revoked on the Sessions card, "log out everywhere" and a game password written log
  out the characters the revoked tokens opened, at once (D-self-service-logout): each is sent an ordinary logout
  request, then its connection is closed, as a client going away closes it, so a fight or a duel holds it as upstream
  holds a lost connection (RSCConnectionHandler.java:149, UnregisterRequest.java:50-69), never sooner. A ban stays a
  kick. A token revoked another way (an expiry, an unlink) ends its link at the link's next check, within a minute
  (ERROR 11), its players logged out the same way. None is minted for a banned user, another user's character, or a world outside the character's realm.
- The token is never in a URL, the history, a `Referer` or the page's storage: the frame fetches it with a JSON `POST`
  (`no-store`) and hands it to the client, which keeps it in memory alone (its "remember me" file saves only what is
  typed into the login screen, and only where the world asks for it). No log takes it: the inbound log records a
  player's packets after the login, a secret's withheld; the login packet is not among them.
- A user with no game password set plays in the browser all the same: the website's sign-in is the proof.
- **The launcher's and runners' sessions** (`V18__launcher.sql`, `docs/launcher.md` §4): one token per sign-in of a
  launcher (a loopback redirect with PKCE, the user's Approve on `/launcher`) or a headless runner (a device code the
  user approves on `/link`), of kind `launcher` or `runner`, naming no account and no realm: it logs in every character
  of its user in every realm, and opens the launcher's own API, until it goes 90 days unused. The user lists and revokes
  them with their website sessions; a revocation logs out the characters it logged in, as above.

## The API

JSON; errors `{"error", "message"}`: 400 `rules`, 401 `unauthorized`, 403 `forbidden`, 404 `not_found`, 409 `taken`,
429 `rate_limited` (with `Retry-After`), 503 `database_unavailable`. The session is the `fastrsc_session` cookie
(`HttpOnly`, `SameSite=Lax`); every signed-in route asks the database for it at the call.

**Signing in**

| Route | What |
|---|---|
| `GET /api/site` | `{providers: [{id, name, start}], onlineLimit, realms: [{realm, label, tickMs, skills, combatXpRate, skillingXpRate}]}`: what the sign-in page offers, the sign-up policy's default online limit (the Rules' and the FAQ's number), and each realm's card label (`site.realm.<key>.label`) and its conf's facts; also sent in every page of the site (`SiteBoot`) |
| `GET /api/auth/oauth/{provider}/start?return=<path>` | 302 to the provider (Discord) with state and PKCE; sets the `fastrsc_oauth` binding cookie (path `/api/auth/oauth`, 10 minutes) |
| `GET /api/auth/oauth/{provider}/callback` | the provider's return: 302 to `<path>?login=ok` with the session cookie; or `login=denied` (the grant refused), `expired` (a state not this browser's, used before, or past 10 minutes), `failed` (the provider's answer unusable), `refused`, `unavailable`; a first sign-in while `site.invite_codes` names any, 302 to `/login?login=invite&return=<path>`, no user made, the binding cookie kept |
| `POST /api/auth/oauth/invite` `{code}` | the invite code for this browser's held first sign-in: the right one makes the user, `{to}` `<path>?login=ok` with the session cookie (or `refused`, `unavailable`); 403 `invite` for a wrong one (the fifth gives the sign-in up); `{to}` `/login?login=expired` with none held |
| `POST /api/auth/logout` | this session ends |
| `GET /api/auth/status` | the map's: `{authed, username, staff, characters, …}` |

**The signed-in user**

| Route | What |
|---|---|
| `GET /api/me` | `{user: {label, rank, groupName, bannedUntil, muteExpires, globalMute, createdMs, onlineLimit: {online, limit, override}, nextCreateMs, logins: [{provider, subject, username, displayName, avatar, linkedMs, lastUsedMs}], accounts: [{name, createdMs, characters: [{realm, totalLevel, combatLevel, questPoints, online: {world, worldName} or null, lastSeenMs, lastWorld}]}]}, needsFirstCharacter, session: {via, staff, expiresMs}}`, no database id, a character named by its account's name and its realm (a staff session's `user` carries its `handle`, which the staff pages name users by): a character in every realm whose worlds have booted, `lastSeenMs` 0 while it has never logged in, `onlineLimit.online` its characters online now, `nextCreateMs` when its next account may be made (0 now), `lastWorld` the world the character is on, else its last session's (null for none); `needsFirstCharacter` while the user owns no account, when `/api/me/sessions`, `/api/me/history`, and `/api/me/characters/{realm}/{name}` answer 403 `first_character` until the first is made (`/api/me`, the name check, `POST /api/accounts` and the logouts answer anyway); the site's `/welcome` makes it |
| `GET /api/me/sessions` | the user's live website sessions: `{current, sessions: [{id, createdMs, lastSeenMs, expiresMs, peer, userAgent, via}]}` |
| `GET /api/me/history?before=<ms>&limit=<n>` | the user's game sessions, newest first (at most 200): `{sessions: [{loginMs, logoutMs, ended, account, realm, world, ip, client}]}` |
| `POST /api/me/logout-everywhere` | every website session of the user ends, this one too: `{ended}` |
| `GET /api/names/{name}` | `{name, available, code, reason}`: registration's rules in every realm, reserved names, free by name and hash, no former name; `code` why not, `characters`, `length`, `not_allowed`, `taken` or `kept` (another account's former name), and `reason` the same as a sentence |
| `POST /api/accounts` `{name}` | 201 a new account `{name, createdMs, characters: []}`: the name claimed in every realm; 429 `rate_limited` while the user's creation bucket is empty (`Retry-After`, and `nextMs` when the next may be made), 403 without a login (the policy), 409 taken |
| `POST /api/play/token` `{world, character}` | a login token for the browser client, `character` an account's name in any case, the world's realm its realm: `{account, token}`, the name and password its login sends; 404 for a character not the user's in that realm or a world the browser client does not play, 403 for a banned user, 429 past `site.play_tokens_per_minute` |
| `GET /api/me/characters/{realm}/{name}` | a character of the user's in full, its account's name in any case: `{account, realm, skillCur, skillMax, skillXp, combatLevel, questPoints, fatigue, inventory, bank, worn, x, y}`: whole experience; the combat level the game's (`ViewUpdater.combatLevel` of the max levels under the realm's `combat_level_non_melee_mask`); fatigue the client's percent; `inventory`, `bank` and `worn` stacks `{id, amount, noted, worn}`, `worn` the equipment tab's then the inventory's worn; 404 for none of theirs |
| `GET /api/hiscores/{realm}?table=&mode=&page=&name=` | anyone's: a page of 21 of the realm's hiscores as rsc.vet ranks them (Website-Portal `app/Http/HiscoresController.php`). `table` `overall` (total level, then experience), `skill:<index>` (who reached the limit first, then experience, level 30 up; `skill:3`, hits, is rsc.vet's Fighting), `npc:<id>` or `npcs` (kills); `mode` 0, or iron man mode 1 to 3; every user's, staff too (rsc.vet's take players only, group 8 and up), no ban in force, no account hidden from the map (`::mapoptout`), no Transfer iron man; ties by the character made first. `{rows: [{rank, account, level, value, iron}], total, page, pages, perPage, found, modes, skills}`, `value` whole experience or kills, `name` narrowing the rows to those holding it (any case), each its rank kept, `total` and `pages` theirs, `found` the rank of the row that is `name` exactly |
| `GET /api/activity` | anyone's: each realm in figures, `{realms: [{realm, recent, characters, upSinceMs, combatXpRate, skillingXpRate}], windowMs}`: the characters that played in the last 48 hours, its characters, when its longest-running live world started (null while none is up), and its conf's experience rates; read at most once a minute |

**Staff** (the `users` capability)

The staff routes name a user by its handle (`users.handle`, V21): 8 random characters of the base32 alphabet without i,
l, o and u, made with the user; a user's id is in no route, answer or page.

| Route | What |
|---|---|
| `GET /api/staff/users?by=subject|login|account|handle&q=` | `{users: [{handle, label, rank, groupName, logins, accounts}]}`, at most 50 |
| `GET /api/staff/users/{handle}` | the user as `/api/me` gives a staff session's |
| `POST /api/staff/users/{handle}/logins` `{provider, subject, move}` | links a login; `move` takes a subject from a user with no account, no other login and no rank (a stray first sign-in), else 409 |
| `POST /api/staff/users/{handle}/logins/{provider}/unlink` `{}` | unlinks it; the sessions it started end |
| `PUT /api/staff/users/{handle}/online-limit` `{limit}` | how many characters they may have logged in at once, or `null` for the default |
| `PUT /api/staff/users/{handle}/rank` `{rank}` | their rank (`manage_ranks`), `docs/staff-pages.md` §4 |
| `PUT /api/staff/users/{handle}/ban` `{minutes, reason}` | banned, -1 for good, 0 lifted (`ban`), `docs/staff-pages.md` §4 |
| `PUT /api/staff/users/{handle}/mute` `{minutes, global, shadow, reason, force}` | muted, -1 for good, 0 lifted (`mute`), `docs/staff-pages.md` §4 |
| `PUT /api/staff/users/{handle}/ban-related` `{minutes, reason}` | every user related by address banned (`ban_related`), `docs/staff-pages.md` §4 |
| `PUT /api/staff/users/{handle}/mute-related` `{minutes, shadow, reason, force}` | every user related by address muted (`mute`), `docs/staff-pages.md` §4 |
| `POST /api/staff/users/{handle}/kick` `{}` | their characters online kicked (`kick`), `docs/staff-pages.md` §4 |

## Left out, and why

- **Deleting an account.** Every world's account index learns of an account by the bus (`Wire.ACCOUNT`) and has no
  message that removes one, so a deleted name would stay in every running world's index until its boot (`docs/account-
  changes.md` §1: one value per identity, every world's copy current). A released name taken by another person would
  also inherit every friends and ignore list entry of it, which are keyed by the name's hash, and the staff rows and
  login history of the old account. Clean deletion needs an account-gone notification and a retired-name rule (the
  former names already are one); until then an admin renames a mistaken account (`AccountsCli rename`).
- **Concurrent play per (account, realm)**: unchanged, one session per account (below).

## Concurrent play (open)

The user would allow one account online in **both** realms at once (one session per account per realm, each a
character against the online limit). Today a session is per account, one at a time deployment-wide.

What per-realm sessions would need:
- `game_sessions` keyed by (account, realm) instead of account.
- **Private messages and friends:** friends and PMs are cross-world and cross-realm today, addressed by name. A PM to
  a name online in two realms should arrive at both sessions; a friend's status (which world) has to pick one or list
  both; "logged in"/"logged out" notifications fire per realm. This touches the bus's presence and the social code.
- Clans and anything else addressed by account name, checked the same way.

The user's view: people would enjoy it, but the social changes may not be worth it yet. A reasonable order: keep
one session per account at first, with the schema already keyed so per-realm sessions are a later code change.

## Later

- A logged-in user sees all their accounts and characters on the map, in detail (the map's owner view already takes
  every account of the session's user).
- Possibly controlling them from the map (the map as a game client, `docs/2026-11-24-world-map.md`).
- Grants for the online limit; a user's own linking of a second provider.
