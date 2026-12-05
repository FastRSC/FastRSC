# The website's pages (`web/frontend`) and the move of the world map into fastrsc

The website (`docs/deploy.md`, The website) serves pages of its own beside the map: `web/frontend`, a Vite, TypeScript
and React package built by Gradle and put in the web jar. This file says how that is built and served now (§1), and
exactly what moves into it from rsc-map-renderer when the world map app and `fastrsc-map`'s server code leave the
published repo (§2 to §5). The plan's reasons are the user's (2026-11-29): the published repo holds libraries only;
the world map app, the map service and the staff pages are fastrsc's (`docs/2026-11-24-world-map.md`).

The move is done (§7): the world map app is `src/world/`, the map service `web/src/main/java/fastrsc/web/map/`
(`fastrsc.web.map`), the stand-alone map (`MapServiceMain`, `deploy/fastrsc-map.service`) retired for the one web JVM,
and `/` is the home page (§1.1), an old map link (`/?world=…`) redirected to `/map` with its query. §2 to §6 are the
plan as it was made, kept for what moved where.

## 1. What is built and served now

**The package.** `web/frontend/` is an npm package with one directory per page under `src/`, each with its own
`index.html`:

| Page | Sources | Served at | Now |
| --- | --- | --- | --- |
| `home` | `src/home/` | `/` and its routes (§1.1) | the home page: the realms, their worlds, a world's play page, the user's characters and account; the staff pages (`src/staff/`, a chunk of its own loaded on `/staff`, `docs/staff-pages.md`) |
| `world` | `src/world/` | `/map` and every route below it | the world map app |

Both compile rsc-map-renderer's libraries from source, by alias, as the bot's runner does
(`runner/src/main/frontend/vite.config.ts`): `@world3d` is `viewer/src/index.ts`, `@livemap` is
`live-map-web/src/index.ts`, and `@world3d/<path>`, `@livemap/<path>` a file under their `src/` (the tokens,
`@world3d/ui/tokens.css` and `@world3d/ui/overlay.css`, are not exported by the index). The toolchain is
live-map-web's: the same `package.json` dependencies and lock, the viewer's eslint rules
(`viewer/eslint.config.base.js`), the same prettier and tsc settings, `node --test` for the unit tests.

**Which checkout.** The one `fastrsc.mapRenderer` names, as for `:web`: the vendored `rsc-map-renderer/` (a subtree
of headless-bot-java's, `clients/README.md`), or another with `-Pfastrsc.mapRenderer=<dir>`. Gradle writes where it is to
`web/frontend/target/renderer/` (`:web:frontend:renderer`): `tsconfig.json`, which the package's `tsconfig.json`
extends (the aliases, and the libraries' ambient declarations), and `renderer.json`, which `vite.config.ts` and
`eslint.config.js` read (`renderer.ts`). Running npm by hand needs that task run once.

**The build.** `settings.gradle.kts` includes the checkout's `build-logic` as a plugin build and `:web:frontend`.
`web/frontend/build.gradle.kts`
applies rsc-map-renderer's `npm-packages` plugin (Node.js 26.2.0, downloaded by Gradle into `web/frontend/target/nodejs`
from the Node.js repository the settings add):

| Task | What |
| --- | --- |
| `:web:frontend:npmCi` | `npm ci` in `web/frontend`; with the included build's `:live-map-web:npmCi` and `:viewerNpmCi`, whose `node_modules` the libraries' sources import from |
| `:web:frontend:lint` | `prettier --check` and `eslint` |
| `:web:frontend:typecheck` | `tsc --noEmit`, over the pages and every library source they import |
| `:web:frontend:test` | `node --test src/**/*.test.ts` |
| `:web:frontend:bundleHome`, `bundleWorld` (`bundle`) | `vite build` of each page with its path as the base, into `target/pages/<page>/`, after the three checks |

`:web` takes `target/pages/` through the frontend's `pages` configuration into its resources as
`fastrsc/web/pages/<page>/`, so `:web:shadowJar` (and `:web:test`) build and check the pages; `:web:check` depends on
`:web:frontend:check`. `WebMain.PAGES` serves each as a `MapService.HostPage`: its `index.html` at the path and at any
route below it, its `assets/` for good, everything else `no-store` (`CachePolicy`). The root page is the exception: it
owns no path below `/`, so it names its routes (`Home.ROUTES`), and only those serve its `index.html`; any other path is
the other pages' or a 404.

**Tests.** `:web:check` runs the frontend's lint, typecheck and unit tests (the world app's beside its sources), and
`WebMainTest` checks the pages are served at their paths and routes and their assets kept, and an old map link's
redirect; `HomeEndpointsTest` the home page's own reads.
The world map's browser checks are `e2e/jank.mjs`, `loginThroughRestarts.mjs` and `fogThroughCameraMoves.mjs`, run by
hand against a website the web module's `E2eHost` runs over a scratch database and a real bake, fed by `e2e/fakes.py`
(each script's header says how); they import the libraries' `cdp.mjs` from the checkout. `:web:browserTest` (tag `browser`, not part of `check`: it needs a Chromium, `CHROMIUM` and `CHROMIUM_FLAGS` as
rsc-map-renderer's `e2e/cdp.mjs` reads them) runs the pages in headless Chromium against the website over a scratch
database: `StaffPageBrowserTest` the staff pages signed out, as a player and as staff, at desktop and phone width; `HomePageBrowserTest` walks the home page from a realm's Play to a world's play page, then signed in through the
characters under the play page to a character and the account page, and at a phone's width;
`PlaceholdersBrowserTest` each page's reads held back, its placeholders in place and the content landing where they stood,
at both widths; each step's capture is in `web/build/browser/`. `HomeDemoHost` runs the home page over a scratch database with something to show (two realms of
real bakes fed by `e2e/fakes.py`, a user with 75 accounts in both, a Discord login), for a look at it by hand; its
header says how.

### 1.1 The home page

The copy (the headline, the play page's three ways to play, the news, the small pages, the name
check's reasons, the footer) is in `src/home/content.ts`, and nowhere else. Every page has
the site's top bar (`src/home/SiteBar.tsx`), the site's name (`/`), Play, Map, Rules, Hiscores and FAQ, then Log in (straight to
the provider's sign-in, back to the page after, while the website offers one alone; else `/login`) or the user's initial
and name, a link to their account page, its row as wide as the page's content and centred; a phone has the same five in a tab bar at the
foot. The map's page (`/map`) has the same bar at the map's full width, the map's world button and search after the
links, its view toggle before the user's link, and a phone's tab bar under the map; its Log in is the site's. A page of the site's is sent
with its boot facts (`<script id="boot">`, `SiteBoot`): the `/api/me` answer for the request's session (null signed
out), the `/api/site`, `/api/worlds` and `/api/activity` ones, and the `/api/realms/players` one
(`realmPlayers`), so the first paint draws who is signed in, each realm's card facts, figures and shot, the worlds and the
hiscores' skills without asking first. Beside them go its link-preview tags (`LinkTags`, Open Graph's and Twitter's, for
Discord and the like, which run no script): `og:site_name` FastRSC, `og:type`, `og:title` (`/` the headline, "FastRSC ·
RSC botting server"; a realm's play page "Kimchi · FastRSC", a world's "Kimchi · World 1001 · FastRSC"; the map or the
hiscores of a realm "Kimchi · Map · FastRSC"; any other page its name, "FAQ · FastRSC"), `og:description` the online
counts while known ("Kimchi: 12 online · Radium: 3 online", a realm's "12 online", a world's "5 online" or
"Offline"), `og:url`, `og:image` (`/api/realms/{key}/card.png?v=<5-minute bucket>`, or `card.jpg` for a realm with a 3D card, the page's realm's: the realm a
route or `?world=` names, else the realm of the world with the most players now, the first realm among equals or while
no count is known) with its type and size, `twitter:card` `summary_large_image` and `theme-color` the accent. Every URL
is absolute, on `site.public_url`, else the request's own scheme and host. Whatever a page is still waiting for is a
muted block in its content's place and size (`src/home/Skeleton.tsx`, one style, breathing, still under reduced motion):
the rows of a table, a figure, a map not yet drawn, the staff pages while their code comes. Every number is written in English (`1,063`) whatever the browser's language
(`num` in `src/home/numbers.ts`, the renderer's `@world3d/numbers`). Its routes:

| Route | What | Reads |
| --- | --- | --- |
| `/` | each realm a big card, the whole of it a link to its play page, over its map as the 2D map draws it (`@livemap`'s floor layer and player dots, `src/home/RealmView.tsx`), or for a realm with a card bake its crowd as the 3D map draws it (`src/home/RealmView3d.tsx`: the frame `/api/realms/players` names, each new one faded in over the last), its shot the website's, one for every viewer (`/api/realms/players`): one of the realm's busiest places, the next every few seconds, while no one is about a spot of its land at random each shot, a new one faded in over the last (the first held under reduced motion, as the map's clouds are), asked with its players and the online count about once a second while the card is on screen, the first in the page's boot facts; its label (`site.realm.<key>.label`) beside its name; in figures, every one from the first paint, "—" until known: online, played in the last 48 hours, the XP rate and the tick (its conf's); while none of its worlds is up, only "offline" under a red dot; Play at the row's end (one online count: the site cannot tell a bot from a person); the latest news; the footer | `/api/realms`, `/api/worlds`, `/api/realms/players`, `/api/activity`, `/api/site`, the realm's floors |
| `/worlds` | Play: the play page of the realm this browser showed last (`localStorage`), else the first realm's, the address replaced with its `/worlds/<realm>` | |
| `/worlds/<realm>`, `/play/<world>` | a realm's play page, one page across the realms: at its top the realm switch (the hiscores' control, the realm shown filled, each realm its `/worlds/<realm>`), which the whole page follows; its worlds (searched, and sorted by a click on a column's heading, players to start; a world its number, and its name only where it says more than the realm and number; its load the median tick's work as a share of its tick, the realm's where its feed says none), the busiest picked unless the address names one, and three cards beside them for it: the browser client, the primary one (while the world advertises a WebSocket: signed in, its Play brings the characters to the front, moved out of the page into a dialog over it under a shade (Escape, the shade or the close button put them back), whose rows' Play start the client; signed out, `/play/web?world=<n>`), the map (`/map?world=<n>`), and the launcher for the browser's system from the latest GitHub release (the others a click away); no client is listed on its own. Signed in, a new account under the worlds, under the cards on a phone, and the user's characters in the page's realm under them all (`#characters`, `?c=<name>` the one open); off a phone the page is one screen high, footer and all, the characters' table taking the rest and scrolling inside (the hiscores' rows likewise); the realm switch is the page's only realm control | `/api/worlds`, `/api/site`; signed in, the characters' |
| `/play/web` | the browser client's page, served while the settings name a client (`SiteBoot`; its frame and the client's files are the map service's, `PlayEndpoints`): the site's top bar as the map's, its links at the bar's full width, after them a world button, Fullscreen before the user's link; the client (`/play/web/frame?world=<n>`) in a frame filling the rest, above a phone's tab bar; with `&character=<account name>` (`Cedar`, a space `%20`), kept across a pick, the frame logs a signed-in user's client in as that character with a login token; the frame is drawn only once the user is known. The world button opens the world panel (`WorldPanel`, below), the worlds that serve the browser client; without `?world=` the panel is open | `/api/worlds`, `/api/site` |
| `/welcome` | a user who owns no account makes their first here, the characters page's name field, before their characters, account and play pages and the browser client's open (each opens on this step, from the page's first paint, `?return=` the page asked for); then that page, else their characters, the new one highlighted | `/api/me`, `/api/names/{name}`, `POST /api/accounts` |
| `/characters`, `/characters/<realm>/<name>` | the play page's lower half, which the address moves to: the play page of the named character's realm, else of the one last played, at `#characters` (`?c=<name>` the one named, its account's name in any case, the page's realm its realm). The user's characters in the page's realm in one table (searched, online only, sorted by last played), each row ending in the same Play button, the browser client logged in as the character (`/play/web?world=<n>&character=<name>`, the world the page shows; the frame mints its login token); the new account over them on the play page (its name checked as typed, why not under it, or while the user's creation bucket is empty when the next can be made, "Next in 9 min"); a character's map and the game's panels beside it, `@livemap`'s (`StatsPanel`, `InventoryGrid`, `EquipmentDoll`, `BankGrid`), tabs with the game's own icons (`PanelTabIcon`), or one under another on a phone | `/api/me`, `/api/names/{name}`, `POST /api/accounts`, `/api/me/characters/{realm}/{name}` |
| `/hiscores`, `/hiscores/<realm>` (`?skill=<name>`, `fighting` the hits table's; `?npc=<Name_With_Underscores>` or `?npc=all`; `?mode=`, `?page=`, `?name=`; the older `?t=` still read) | a realm's hiscores as rsc.vet offers them (the realm switch at the top, `RealmSwitch`): a mode (all, or an iron man mode the realm has), Overall, Fighting and each skill by experience, or an NPC's kills, each NPC with its portrait (`@world3d`'s `NpcIcon`); everyone's characters, staff too; 21 a page; a name typed narrows the rows to those holding it, any case, each its rank kept, the page links over them, the name itself marked. The realm shown is filled; the skills are the site's facts, whole at the first paint; the columns and the table's 21 rows and page links keep their place, and a table's rows stay until the next one's come | `/api/hiscores/{realm}`, `/api/site` |
| `/news`, `/faq`, `/rules` | the news, and the small pages, from `content.ts`; the Rules' bots and the FAQ's characters the sign-up policy's online limit; the FAQ links the source (AGPL-3.0, `SOURCE`) and thanks OpenRSC (rsc.vet) | `/api/site` |
| `/account` | the linked logins and log out; Sessions (`docs/launcher.md` §4.4): this browser first, then the user's other website sessions and their launchers' and runners' by last use, each with its name, kind, address (hidden on a phone) and time since its use and, but this browser, Revoke, then log out everywhere; the login history | `/api/me`, `/api/me/sessions`, `/api/me/history`, `PUT /api/me/game-password`, `POST /api/auth/logout`, `POST /api/me/sessions/{id}/revoke`, `POST /api/me/launchers/{id}/revoke`, `POST /api/me/logout-everywhere` |
| `/staff`, `/staff/p/<account>`, `/staff/u/<handle>`, `/staff/characters`, `/staff/logins`, `/staff/audit`, `/staff/ips` | the staff pages (`docs/staff-pages.md`; a user by its handle; `/staff` the characters, its address moved to `/staff/characters` with its query kept), for a session whose group holds a staff capability (`/api/me`'s `session.staff` and `session.capabilities`); the top bar has a Staff link for it. Signed out, a 302 to `/login` (`SignInGate`); a player is sent home | `/api/staff/*` |
| `/login` | the providers' sign-in buttons ("Log in with Discord"), back to `?return=` after (a path of the site's own, as `OAuthEndpoints.safe` takes one, else the characters). Signed out, `/characters`, `/account`, `/welcome` and the browser client's page and frame are a 302 here from the website (`SignInGate`), the page asked for its return, query kept; the page does the same on its own navigation. At `?login=invite` (a first sign-in while `site.invite_codes` names any) the buttons give way to an "Invite code" field and Sign up, "Wrong code" under it for a wrong one; the right one goes on to the page asked for | `/api/site`, `/api/auth/oauth/{provider}/start`, `/api/auth/oauth/invite` |
| `/link` | while `site.launcher` is on: a launcher's or runner's device code approved (`docs/launcher.md` §4.3), behind the sign-in (`SignInGate`), reading no parameter: "Sign in to FastRSC", "Enter the code shown in the launcher.", eight code boxes (paste fills them all) and Continue, "That code didn't work." under them on any failure, then "Sign in to FastRSC?", "<address> requested access <age>", "Only approve this request if you initiated it." with Approve and Cancel; after Approve "You can close this tab.", after Cancel "Cancelled.", a refusal its message |

**The world panel.** One world list across the site (`src/home/WorldList.tsx`, its styles `worldlist.css`): the play
page's worlds card, and in a world button's panel (`WorldPanel.tsx`, the realm switch over the list) on the map's page
and the browser client's, which opens under the button, over the page (on a phone, the map's bottom sheet). A world is its number, its players a bar, its load the median tick's work as a share of its
tick; a full world says "Full" in its count's place, here, in the play page's head and on the world buttons, and stays
a link. The map's panel takes each world's live state and count from its own socket, whether it is full and the load
from `/api/worlds`, which the map's page asks every 5 s (`src/world/MapWorlds.tsx`).

The reads it added: `GET /api/worlds` (each world's realm, whether its feed is live, its player count and median and
95th-percentile tick over the last 90 s as the public map counts them, whether it is full, and whether it serves the
browser client). A world is full at its realm conf's `max_players`, at most the world list's 2,000 slots, counting
every player its feed sends, hidden staff too (`WorldCapacity`);
`GET /api/realms/players` (every realm's card's shot by its key, one answer for every caller, polled by the page once for all its cards, made at most once a tick and kept
by no one, `no-store` (a browser that may keep it makes each request wait for the one still loading it): `{"world", "box": [x0, z0, x1, z1], "players": [x, z, …], "count"}`, `world` the realm's busiest live world, the shot's, kept until another has a tenth more players or it has none; `box` the tiles
shown, z absolute (its floor the ground's or the underground's, kept inside the floor's edges), the website's choice, one of that world's busiest places in turn, found again at each shot from where its players stand then, never the place just shown, a new one every 7 s (each realm's a share of that after the one before it), or while no one is
about a spot at random whose view is mostly land (the realm's public terrain image, its commonest colour the sea), the realm's own view without one, as big as the widest view of the realm's map at the cards' zoom (`RealmShot`); `players` that
world's players the public map shows inside it; `count` the public's count over the realm's live worlds, null while
none is); `GET /api/site` (the sign-in's providers, the
default online limit, each realm's label and its conf's tick, skills and experience rates); `GET
/api/hiscores/{realm}` (a page of a realm's hiscores, `docs/2026-11-27-users-and-accounts.md`); `GET /api/activity`
(each realm in figures: how many of its characters played in the last 48 hours, a session of theirs in the login
history begun or ended in them or still on; its characters; its longest-running live world's start; its conf's
experience rates; read at most once a minute); `GET /api/me/characters/{realm}/{name}` (a character of the user's, by its account's name in any case:
its skills, combat level, quest points, fatigue, inventory, bank, what it wears, and its tile; 404 for another's);
`GET /api/realms/{key}/card.png`
(the realm's link-preview image, `RealmCard`: 1,200 by 630 px, its card's shot as `/api/realms/players` gives it, the
box's floor in the bake's public terrain, wall fills and wall lines, decoded from the level-0 tiles in view, scaled to
fill the image around the box's centre, with the players' dots as the cards draw them; made at most once a minute for
every caller and kept a minute by anyone, `public, max-age=60`; a realm whose floor images cannot be read, a stand-in
bake's, is the cards' backdrop alone; 404 for a key of no realm's); `GET /api/realms/{key}/card3d/{n}.jpg` and
`GET /api/realms/{key}/card.jpg` (the realm's 3D card, `RealmCard3d`, from its card bake, `tools/realm3d/README.md`: frame
`n` of the realm's five-second clock, its crowd from one of the bake's angles, three angles a crowd; drawn once at its
first request for every caller, only now's and its neighbours', and kept for good by anyone, `public, max-age=31536000,
immutable`; `card.jpg` the frame of now, kept a minute, `card.png`'s image while the realm has no card bake of its map
bake). A realm's key is the database's
realm name and the map's alike (`deploy/web.properties`): the characters and the hiscores are matched to the map's
realms by it.

**Bundle size.** The viewer's and live map's `package.json` declare no `sideEffects`, so importing anything from
`@world3d` or `@livemap` bundles the whole library (a page importing `Icon` from `@world3d` was 561 kB, from
`@world3d/ui/icons` 196 kB). The pages import by file for now; declaring `"sideEffects": ["**/*.css"]` in both
libraries would let every page import from the index.

## 2. What moves: the world map app (`live-map-web/src/world/`)

At the move, list `git ls-tree origin/main rsc-map-renderer/live-map-web/src/world/` again: the extraction in flight
promotes the app's generic parts into the libraries, and those stay there as imports. What it was expected to promote
(`frontend-audit.md` §4) and what moves:

| File | Where |
| --- | --- |
| `Inspector.tsx`, `BottomSheet.tsx` (the panel), `LayersPanel.tsx`, `LoginForm.tsx` (endpoint and fields as props) | the libraries (extraction) |
| The 2D overlays: `ActionBubbles2D.tsx`, `Clouds2D.tsx`, `SearchMarks2D.tsx`, `SelectionRing2D.tsx`, `TeleportBubbles2D.tsx`, `WildernessBlank.tsx` | the libraries (extraction) |
| `Transports2D.tsx`, `RouteRows.tsx` | the libraries, or retired for the baked transport owners (extraction) |
| `ViewBoundary.tsx`, `Toasts.tsx`, `useLayoutClass.ts`, the rail part of `camera.ts` | the libraries if the extraction takes them, else they move |
| `App.tsx` (realm and world switcher, public-scope wording, staff capability rules, fastrsc copy, `fastrsc-map.*` storage keys), `main.tsx`, `world.css` (what is left of it) | `web/frontend/src/world/` |
| `worldApi.ts` (`/api/auth/*`, `/api/realms`, the `details` event), `realms.ts`, `WorldList.tsx`, `audience.ts`, `loginState.ts`, `holdings.ts`, `thingParam.ts`, `camera.ts` (the URL and opening camera) | `web/frontend/src/world/` |
| `WorldChat.tsx`, `chatFeed.ts`, `PlayerList.tsx`, `TickGraph.tsx`, `tickTimes.ts`, `tickScale.ts`, `FogTuner.tsx` | `web/frontend/src/world/` |
| `live-map-web/world.html` | `web/frontend/src/world/index.html` (its script `./main.tsx`; its preloads kept) |

The tests beside the library that test the app move with it, into `web/frontend/src/world/`: `audience.test.ts`,
`holdings.test.ts`, `tickScale.test.ts`, `tickTimes.test.ts`, `worldCamera.test.ts`, `worldLogin.test.ts`,
`worldLoginState.test.ts`, and of `follow.test.ts` the cases that read `world/thingParam.ts` (the rest stays with
`follow.ts`). The world app's browser checks move to `web/frontend/e2e/`: `jank.mjs`, `fogThroughCameraMoves.mjs`,
`loginThroughRestarts.mjs` and their fakes, `fakes.py`; they import `cdp.mjs`, which stays in
`live-map-web/e2e/` as the libraries' shared helper and is imported from the checkout (`${RENDERER}/live-map-web/e2e/
cdp.mjs`), as `eslint.config.js` imports the viewer's rules.

Imports change from `../<lib file>` (`../api`, `../worldWire`, `../errors`, `../format`, `../ItemSlots`, …: 21 files
of the library today) to `@livemap`, and from `../../../viewer/src/…` to `@world3d`. Whatever the app imports that the
index does not export is exported by the extraction, or imported by file (`@livemap/<file>`) until it is.

Stays in live-map-web: `worldWire.ts` with `worldWire.golden.json` and `feedWire.golden.json` (the map socket's wire,
which live-map's `WorldWire.java` writes), `pageReload.ts`, `useLiveStream.ts`, `worldPools.ts` and the rest of
`src/*`, and `app/`, the session proxy's live map page.

## 3. What moves: `fastrsc-map`'s server code

All of `rsc-map-renderer/fastrsc-map/` moves into the `web` module (into a package of its own, `fastrsc.web.map`
suggested, or `fastrscmap` kept to keep the diff a move):

- `src/main/java/fastrscmap/`, all 29 classes: the service (`MapService`, `MapSettings`, `MapWeb`, `RealmsEndpoint`,
  `RealmFiles`, `RealmAddress`, `RealmAddresses`, `PageBuild`, `PlayEndpoints`), the feed (`FeedClient`, `FeedWorld`,
  `ChatLine`), the audiences (`ViewScope`, `PublicScope`, `OwnerScope`, `OwnChatScope`, `ScopedPool`, `PublicIds`,
  `KeptIds`, `WorldHub`, `MapStream`), the logins (`StaffAuth`, `StaffLogins`, `AuthEndpoints`), the web plumbing
  (`CachePolicy`, `HostPages`, `ClientAddress`, `WriteGuard`) and `MapServiceMain`;
- `src/main/resources/fastrscmap/`: `logback.xml` (`WebMain` names it) and `play/index.html`;
- `src/test/java/fastrscmap/`, all 28 (tests, `FakeSessions`, `RandomFeed`, `AnonymousViewer`, the two benches), and
  `src/test/resources/fastrscmap/`, the six golden files.

**What stays generic in `live-map`:** everything in `openrsc.livemap`, unchanged. The map service uses
`live.WorldWire`, `stream.StreamClient`, `SameOrigin` and `assets.BakedFiles`, and its tests `live-map`'s test
fixtures; `map-bake` (`BakedTree`, `HiddenArea`) stays the published bake tool. Nothing of `fastrsc-map` needs to go
into `live-map` for the move. `CachePolicy`'s host pages, `ClientAddress` and `WriteGuard` are generic enough to be
offered to `live-map` later, if the session proxy wants them.

**The build** (`web/build.gradle.kts`): `implementation("openrsc.bot:fastrsc-map")` becomes `openrsc.bot:live-map` and
`openrsc.bot:map-bake` (with `fastrsc-map`'s exclusion of the bake-only modules, `world3d-bake`, `map2d`,
`client-render`, `nav`, and of the BOM as now), plus Jackson and logback; tests take
`testFixtures("openrsc.bot:live-map")`. `GoldenFramesTest` reads `live-map-web/src/feedWire.golden.json` by a path
relative to `fastrsc-map`: it reads it from the checkout instead, by a system property the test task sets from
`fastrsc.mapRenderer`. The map's `-parameters` is already `:web`'s.

**Serving the world page.** `fastrsc-map`'s `processResources` put live-map-web's world bundle in `static/` as
`index.html`, which Spring serves at `/`; `PageBuild.served()` reads `/static/index.html` for the page's build. After
the move the page is `bundleWorld`'s, in the jar as `fastrsc/web/pages/world/`, and `PageBuild` reads that
`index.html` (its entry pattern already takes a script under `<path>/assets/`). Where it is served is the user's call:

- at `/map` (as now, `WebMain.PAGES`), with `/` the homepage-to-be (`docs/2026-11-24-world-map.md`, "Public URL");
  the production deploy script's health check (`curl /`) and every link to the map today (`/?world=…`) then need `/` to stay the
  map, or redirect to `/map` keeping the query, until the homepage exists; or
- at `/`, which `MapService.HostPage` refuses today (a path needs a segment): the map service then gives the host its
  root page (a `HostPage("/", …)` checked against `/api`, `/assets`, `/c`, `/play` and the other pages) and serves no
  page of its own.

**`MapServiceMain`**, the stand-alone map logging in over the admin API's HTTP (`deploy/fastrsc-map.service`,
`deploy.md` "The world map"), comes along unless the user retires it for the one web JVM; `StaffLogins.adminApi` goes
with it if so.

## 4. How the bundle reaches the jar

As now (§1): `:web:frontend:bundleWorld` builds `target/pages/world/` from `web/frontend/src/world/` with the
libraries by alias; `:web:processResources` copies it to `fastrsc/web/pages/world/`; `WebMain.PAGES` serves it, and
`PageBuild` reads its `index.html`. rsc-map-renderer then builds no world bundle: `live-map-web/build.gradle.kts`
drops `bundleWorld` and the `worldBundle` configuration, and `fastrsc-map`'s `mapPage` goes with the module. The web
jar holds both pages' bundles, Spring's `static/` none.

## 5. The production deploy script

The production host's deploy script, kept outside this repository, needs no change for this branch: `build_web`
already runs `:web:shadowJar` with `-Pfastrsc.mapRenderer="$WORK/bot/rsc-map-renderer"` in its fastrsc worktree, which
now also downloads Node.js into `$WORK/fastrsc/web/frontend/target/nodejs`, runs `npm ci` there and in the bot
worktree's `viewer` and `live-map-web` (as the world bundle already did), lints, type-checks and tests the pages, and
bundles them into the jar. A page that fails its checks fails the website's build, and the deploy stops before
anything is shipped. The deployed jar's name (`fastrsc-web-<server sha>-<map sha>.jar`) already covers both inputs.

After the move:

- The world page's sources are fastrsc's: a change to them is a new `want_srv`, as it should be. The bot's sha still
  matters for the libraries and `map-bake`, so the jar stays keyed by both.
- `build_web` stays as it is: `:web:shadowJar` builds the world page too. `:rsc-map-renderer:map-bake:shadowJar` stays.
- The health check's `curl -sf http://127.0.0.1:43620/` must still pass: if the world page moves to `/map` and `/`
  becomes the homepage, check `/map` (or `/api/realms`) instead, or keep `/` answering.
- `fastrsc-test-map` and `fastrsc-test-admin` are already replaced by `fastrsc-test-web`; nothing else on the box
  changes.

## 6. What the published repo keeps

- `viewer/` (`@world3d`): the 3D viewer and the design system (tokens, overlay, icons, tooltip, search, portraits).
- `live-map-web/` (`@livemap`): the library (`src/*` and its tests), with what the extraction adds; `index.html` and
  `src/app/`, the session proxy's live map page, which is the libraries' generic demo, so no new demo app is needed;
  `e2e/cdp.mjs`, the shared browser helper. Its `world.html`, `src/world/`, the world app's tests and e2e checks, the
  `PAGE=world` branch of `vite.config.ts` and `bundleWorld` go.
- `live-map/`, `map-bake/`, `map2d/`, `world3d-bake/`, the rest unchanged. `fastrsc-map/` goes, from both
  `rsc-map-renderer/settings.gradle.kts` and headless-bot-java's `settings.gradle.kts`, and so do `BUILDING.md`'s
  "Build the fastrsc world map" (its bake part stays as the bake tool's) and the README's `fastrsc-map/` row.
- A library check that needs a page to run against (a browser check of a shared component) runs against `app/`, or a
  page of its own under `e2e/`, never a fastrsc page.

## 7. Order

1. This branch: the receiving end (§1).
2. The extraction (in flight, headless-bot-java): the generic components into `@livemap` and `@world3d`, with
   `sideEffects` declared.
3. The move, as one fastrsc branch and one headless-bot-java change landing together: fastrsc first (it builds against
   the checkout that still has `src/world/` and `fastrsc-map`, so it can land with both still there), then the
   published repo drops them. The deploy picks the fastrsc side up at once; the bot side only removes.
