import type {Account, AuctionListing, CardMapView, Character, Floors, World} from "./api";

/** The home page's rules, apart from its components: sorting, filtering, health, availability and placing. */

export type WorldSort = "world" | "players";

/** A table's order: the column it is sorted by, and whether the other way round from the lowest first. */
export interface Sort<K extends string> {
    by: K;
    desc: boolean;
}

/** A sortable column: its key, its heading, whether its cells are right-aligned, and its first way when clicked. */
export interface SortColumn<K extends string> {
    key: K;
    label: string;
    right?: boolean;
    /** The most first (a count, a time) rather than the lowest first (a name, a number). */
    desc?: boolean;
}

/**
 * The order after a click on column `key`'s heading: the same column the other way round, else the column, its first
 * way `desc` (the most first for a count, A to Z for a name).
 */
export function sortClick<K extends string>(now: Sort<K>, key: K, desc: boolean): Sort<K> {
    return now.by === key ? {by: key, desc: !now.desc} : {by: key, desc};
}

/** The world list's order until a heading is clicked: the busiest first. */
export const WORLDS_FIRST: Sort<WorldSort> = {by: "players", desc: true};

/** Worlds in `sort`'s order, the ones not live last either way; a tie by number. */
export function sortWorlds(worlds: readonly World[], sort: Sort<WorldSort>): World[] {
    const key: Record<WorldSort, (w: World) => number> = {
        players: (w) => w.players ?? -1,
        world: (w) => w.world,
    };
    const way = sort.desc ? -1 : 1;
    return [...worlds].sort(
        (a, b) => Number(!a.live) - Number(!b.live) || way * (key[sort.by](a) - key[sort.by](b)) || a.world - b.world,
    );
}

/** A character of the user's, with its account's name: a row of the characters' table. */
export interface Row extends Character {
    key: string;
    account: string;
    /** The account's, for ordering a character never logged in by when it was made. */
    accountCreatedMs: number;
}

/**
 * A page of the site to go back to after signing in, as the website takes one (OAuthEndpoints.safe): a path with one
 * leading slash, no scheme or host, no backslash or space, not the API; null for anything else.
 */
export function safeReturn(back: string | null): string | null {
    return back != null && /^\/(?![/\\])[^\s\\]{0,511}$/.test(back) && !back.startsWith("/api/") ? back : null;
}

/** Where the first-character step goes once the account is made: `back`, else the characters, the new one highlighted. */
export function afterWelcome(back: string | null, made: string): string {
    return back == null || /^\/characters(?:[/?#]|$)/.test(back) ? `/characters?new=${encodeURIComponent(made)}` : back;
}

/**
 * Where a row's Play leads: the browser client on `world`, logged in as the character of account `character` in the
 * world's realm (the frame mints its token).
 */
export function playHref(world: number | null, character: string): string {
    return `/play/web?${world != null ? `world=${world}&` : ""}character=${encodeURIComponent(character)}`;
}

/** The account name a query parameter holds; null for none or an empty one. */
export function nameParam(q: URLSearchParams, key: string): string | null {
    const v = q.get(key);
    return v == null || v === "" ? null : v;
}

/** Whether two account names are one account's: names are matched in any case, as the website matches them. */
export const sameName = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();

/** Every account's characters, one in each realm. */
export function rows(accounts: readonly Account[]): Row[] {
    return accounts.flatMap((a) =>
        a.characters.map((c) => ({
            ...c,
            key: `${a.name}:${c.realm}`,
            account: a.name,
            accountCreatedMs: a.createdMs,
        })),
    );
}

export type CharSort = "name" | "combat" | "total" | "seen";

/** The characters' columns, each heading sorting by it: the play page's table's and the browser client's panel's. */
export const CHARACTER_COLUMNS: SortColumn<CharSort>[] = [
    {key: "name", label: "Name"},
    {key: "combat", label: "Cb", right: true, desc: true},
    {key: "total", label: "Total", right: true, desc: true},
    {key: "seen", label: "Last played", right: true, desc: true},
];

/** How often a character's "4 m" moves on, and the user's characters are asked for again while the table is shown. */
export const CHARACTERS_EVERY_MS = 5000;

/** The characters' order until a heading is clicked: by name, A to Z. */
export const CHARACTERS_FIRST: Sort<CharSort> = {by: "name", desc: false};

/**
 * The rows a search and online-only leave, in `sort`'s order, a tie by name A to Z; by last played, the ones online
 * count as the latest.
 */
export function filterRows(all: readonly Row[], q: string, onlineOnly: boolean, sort: Sort<CharSort>): Row[] {
    const needle = q.trim().toLowerCase();
    const out = all.filter(
        (c) => (!onlineOnly || c.online != null) && (needle === "" || c.account.toLowerCase().includes(needle)),
    );
    const name = (a: Row, b: Row) => a.account.localeCompare(b.account) || a.realm.localeCompare(b.realm);
    const seen = (r: Row) => (r.online != null ? Number.MAX_VALUE : seenOrMade(r));
    const key: Record<Exclude<CharSort, "name">, (r: Row) => number> = {
        combat: (r) => r.combatLevel,
        total: (r) => r.totalLevel,
        seen,
    };
    const way = sort.desc ? -1 : 1;
    const by = sort.by;
    return out.sort((a, b) =>
        by === "name" ? way * name(a, b) : way * Math.sign(key[by](a) - key[by](b)) || name(a, b),
    );
}

/** When a row was last seen; for a character never logged in, when its account was made. */
function seenOrMade(r: Row): number {
    return r.lastSeenMs > 0 ? r.lastSeenMs : r.accountCreatedMs;
}

/** "4 m", "3 h", "12 d" since `ms`, as of `now`; "—" for never (0). */
export function ago(ms: number, now: number): string {
    if (ms <= 0) return "—";
    return now - ms < 60_000 ? "now" : lasted(ms, now);
}

/**
 * Why no account can be made yet, as of `now`, the next possible at `at`: "Next in 9 min", "Next in 2 h", "Next in 3 d",
 * rounded up; null once one can.
 */
export function nextAccount(at: number, now: number): string | null {
    if (at <= now) return null;
    const min = Math.ceil((at - now) / 60_000);
    if (min < 60) return `Next in ${min} min`;
    const h = Math.ceil(min / 60);
    return h < 24 ? `Next in ${h} h` : `Next in ${Math.ceil(h / 24)} d`;
}

/** A session's last use as the Sessions card shows it: "now", "5 min", "2 h", "1 d". */
export function sinceUse(ms: number, now: number): string {
    const min = Math.max(0, Math.floor((now - ms) / 60_000));
    if (min < 1) return "now";
    if (min < 60) return `${min} min`;
    if (min < 60 * 24) return `${Math.floor(min / 60)} h`;
    return `${Math.floor(min / 60 / 24)} d`;
}

/** How long ago a sign-in was asked for, `seconds` by the server's clock: "just now", "1 min ago", "5 min ago". */
export function requestedAgo(seconds: number): string {
    const min = Math.max(0, Math.floor(seconds / 60));
    if (min < 1) return "just now";
    if (min < 60) return `${min} min ago`;
    return `${Math.floor(min / 60)} h ago`;
}

/** The browser a User-Agent names, as a person calls it; "Browser" for one it does not name. */
export function browserName(userAgent: string): string {
    if (userAgent.includes("Edg/")) return "Edge";
    if (userAgent.includes("OPR/")) return "Opera";
    if (userAgent.includes("Firefox/")) return "Firefox";
    if (/Chrome\/|CriOS\//.test(userAgent)) return "Chrome";
    if (userAgent.includes("Safari/")) return "Safari";
    return "Browser";
}

/** How long from `from` to `to`, in its largest whole unit: "0 m", "4 m", "3 h", "12 d". */
export function lasted(from: number, to: number): string {
    const min = Math.max(0, Math.floor((to - from) / 60_000));
    if (min < 60) return `${min} m`;
    if (min < 60 * 24) return `${Math.floor(min / 60)} h`;
    return `${Math.floor(min / 60 / 24)} d`;
}

const AUTHENTIC = [
    "attack",
    "defense",
    "strength",
    "hits",
    "ranged",
    "prayer",
    "magic",
    "cooking",
    "woodcutting",
    "fletching",
    "fishing",
    "firemaking",
    "crafting",
    "smithing",
    "mining",
    "herblaw",
    "agility",
    "thieving",
];

/**
 * The skills' sprite names for a character with `count` skills, in the world's order (fastrsc's SkillTable): the
 * authentic eighteen, then runecraft and harvesting where the realm has both. A count it cannot place by name, the
 * nineteenth of a realm with one of the two, is null.
 */
export function skillNames(count: number): (string | null)[] {
    const extra = count === 20 ? ["runecraft", "harvesting"] : [];
    return Array.from({length: count}, (_, i) => (i < 18 ? AUTHENTIC[i] : (extra[i - 18] ?? null)));
}

export type Os = "linux" | "windows" | "macos";

export const SYSTEMS: {key: Os; name: string}[] = [
    {key: "linux", name: "Linux"},
    {key: "windows", name: "Windows"},
    {key: "macos", name: "macOS"},
];

/** The system a browser says it runs on; null for a phone or one it does not name. */
export function detectOs(ua: string): Os | null {
    if (/Android|iPhone|iPad/i.test(ua)) return null;
    if (/Windows/i.test(ua)) return "windows";
    if (/Mac OS X|Macintosh/i.test(ua)) return "macos";
    if (/Linux|X11|CrOS/i.test(ua)) return "linux";
    return null;
}

/** A launcher's download: its address, and its format's name where its system has more than one. */
export interface Download {
    url: string;
    name?: string;
}

const RELEASE = "https://github.com/FastRSC/FastRSC/releases/latest/download";
/** The Flatpak's one-click install, on the launcher's Flatpak repository's site (docs/launcher.md §7.1). */
const FLATPAKREF = "https://fastrsc.github.io/flatpak/io.github.fastrsc.Launcher.flatpakref";

/**
 * The launcher's downloads for each system: the latest GitHub release's assets of those names (docs/launcher.md §6.1),
 * which GitHub serves; the website serves no binary. Linux has the Flatpak (its `.flatpakref`, which the software centre
 * installs from the launcher's Flatpak repository) and the program (its tar.gz), macOS a disk image for each processor.
 */
export const LAUNCHERS: Record<Os, Download[]> = {
    linux: [
        {url: FLATPAKREF, name: "Flatpak"},
        {url: `${RELEASE}/fastrsc-launcher-linux-x64.tar.gz`, name: "Program"},
    ],
    windows: [{url: `${RELEASE}/fastrsc-launcher-windows-x64.exe`}],
    macos: [
        {url: `${RELEASE}/fastrsc-launcher-macos-arm64.dmg`, name: "Apple silicon"},
        {url: `${RELEASE}/fastrsc-launcher-macos-x64.dmg`, name: "Intel"},
    ],
};

/** The launcher's downloads for `os`; null for none. */
export function launcherFor(os: Os | null): Download[] | null {
    return os == null ? null : LAUNCHERS[os];
}

const SEEN_REALM = "fastrsc.realm";

/** The realm whose play page this browser showed last, when it is still one of `realms`; else the first of them. */
export function playRealm(realms: readonly {key: string}[]): string | null {
    let seen: string | null = null;
    try {
        seen = localStorage.getItem(SEEN_REALM);
    } catch {
        seen = null;
    }
    return realms.find((r) => r.key === seen)?.key ?? realms.at(0)?.key ?? null;
}

/** Notes `realm` as the one whose play page this browser showed last. */
export function sawRealm(realm: string): void {
    try {
        localStorage.setItem(SEEN_REALM, realm);
    } catch {
        // Without storage Play opens the first realm's page.
    }
}

/**
 * Whether a realm's busiest world is still to be known: the worlds not in yet, or one of the realm's whose feed the
 * website has not heard from since it started (`pending`), whose count may be the largest.
 */
export function busiestUnknown(realmWorlds: readonly number[], worlds: readonly World[] | null): boolean {
    return worlds == null || worlds.some((w) => realmWorlds.includes(w.world) && w.pending);
}

/** The world a realm's play page opens on: its busiest live one, else its first. */
export function defaultWorld(realmWorlds: readonly number[], worlds: readonly World[] | null): number | null {
    const live = (worlds ?? []).filter((w) => realmWorlds.includes(w.world) && w.live);
    const busiest = [...live].sort((a, b) => (b.players ?? 0) - (a.players ?? 0) || a.world - b.world).at(0);
    return busiest?.world ?? realmWorlds.at(0) ?? null;
}

/**
 * The character of the user's the browser client logs in as in `realm`, by its account's name as the account spells it:
 * the one `asked` names (in any case), when it is the user's there; else the one seen last, the newest account's on a
 * tie; null without any.
 */
export function playAs(accounts: readonly Account[], realm: string, asked: string | null): string | null {
    const here = accounts.flatMap((a) =>
        a.characters
            .filter((c) => c.realm === realm)
            .map((c) => ({name: a.name, seen: c.lastSeenMs, made: a.createdMs})),
    );
    const named = asked == null ? undefined : here.find((c) => sameName(c.name, asked));
    if (named) return named.name;
    here.sort((a, b) => b.seen - a.seen || b.made - a.made);
    return here[0]?.name ?? null;
}

/**
 * Where a tile is on its floor's image, as shares of the image's width and height; null off the ground floor. The
 * image is the floor west to east mirrored, a tile a cell (the bake's), as the map draws it.
 */
export function floorPoint(
    x: number,
    z: number,
    f: Pick<Floors, "width" | "floorHeight">,
): {x: number; y: number} | null {
    if (z < 0 || z >= f.floorHeight || x < 0 || x >= f.width) return null;
    return {x: (f.width - x - 0.5) / f.width, y: (z + 0.5) / f.floorHeight};
}

/** A sanction in force: "Banned" for good or until, with its reason, "Muted" until, else null. */
export function sanction(
    u: {bannedUntil: number; banReason?: string | null; muteExpires: number; globalMute: number},
    now: number,
): {kind: "Banned" | "Muted" | "Global mute"; until: number | null; reason: string | null} | null {
    const reason = u.banReason ?? null;
    if (u.bannedUntil === -1) return {kind: "Banned", until: null, reason};
    if (u.bannedUntil > now) return {kind: "Banned", until: u.bannedUntil, reason};
    if (u.muteExpires === -1) return {kind: "Muted", until: null, reason: null};
    if (u.muteExpires > now) return {kind: "Muted", until: u.muteExpires, reason: null};
    if (u.globalMute === -1) return {kind: "Global mute", until: null, reason: null};
    if (u.globalMute > now) return {kind: "Global mute", until: u.globalMute, reason: null};
    return null;
}

/** A hiscores table on offer: as `/api/hiscores` names it, its label, and its skill's sprite (none for Overall). */
export interface HiscoreChoice {
    key: string;
    label: string;
    skill: string | null;
}

/** The hits skill's index, whose table rsc.vet calls Fighting (Website-Portal, resources/views/hiscoreskill.blade.php:28). */
const HITS = 3;

function skillLabel(name: string): string {
    if (name === "runecraft") return "Runecrafting";
    return name.charAt(0).toUpperCase() + name.slice(1);
}

/**
 * A realm's skill tables, as rsc.vet offers them (Website-Portal, HiscoresController.php:113-117): Overall, Fighting
 * (the hits skill's), then every skill after hits; attack, defense and strength have none of their own.
 */
export function hiscoreTables(skills: number): HiscoreChoice[] {
    const names = skillNames(skills);
    const out: HiscoreChoice[] = [
        {key: "overall", label: "Overall", skill: null},
        {key: `skill:${HITS}`, label: "Fighting", skill: "hits"},
    ];
    for (let i = HITS + 1; i < names.length; i++) {
        const n = names[i];
        if (n) out.push({key: `skill:${i}`, label: skillLabel(n), skill: n});
    }
    return out;
}

/** A skill table's name in an address: its label's, lower case (`fighting`, `ranged`, `runecrafting`). */
const skillParam = (i: number): string | null => {
    const n = skillNames(20)[i];
    return i === HITS ? "fighting" : n ? skillLabel(n).toLowerCase() : null;
};

/** An NPC's name in an address: its spaces underscores (`Ice_Queen`). */
const npcParam = (name: string) => name.replaceAll(" ", "_");

/**
 * The hiscores table an address names: `?skill=<name>` (`fighting` the hits table's), `?npc=<Name_With_Underscores>` or
 * `?npc=all`, or the older `?t=skill:<index>`, `npc:<id>`, `npcs`; Overall for none, or one it does not know.
 */
export function hiscoreTableOf(q: URLSearchParams, npcs: readonly {id: number; name: string}[]): string {
    const skill = q.get("skill")?.toLowerCase();
    if (skill) {
        for (let i = HITS; i < 20; i++) if (skillParam(i) === skill) return `skill:${i}`;
        return "overall";
    }
    const npc = q.get("npc");
    if (npc) {
        if (npc.toLowerCase() === "all") return "npcs";
        const found = npcs.find((n) => npcParam(n.name).toLowerCase() === npc.toLowerCase());
        return found ? `npc:${found.id}` : "overall";
    }
    const t = q.get("t") ?? "overall";
    return /^(overall|npcs|skill:\d+|npc:\d+)$/.test(t) ? t : "overall";
}

/** The address parameter naming hiscores `table`, as {@link hiscoreTableOf} reads it; none for Overall. */
export function hiscoreTableParam(table: string, npcs: readonly {id: number; name: string}[]): [string, string] | null {
    if (table === "npcs") return ["npc", "all"];
    const skill = /^skill:(\d+)$/.exec(table);
    if (skill) {
        const name = skillParam(Number(skill[1]));
        return name ? ["skill", name] : null;
    }
    const npc = /^npc:(\d+)$/.exec(table);
    if (npc) {
        const found = npcs.find((n) => n.id === Number(npc[1]));
        return found ? ["npc", npcParam(found.name)] : null;
    }
    return null;
}

/** The address `path` + `search` with its page, of `from` rows a page, moved to the page of `to` rows holding its first row. */
export function repaged(path: string, search: string, from: number, to: number): string {
    const q = new URLSearchParams(search);
    const page = Number(q.get("page") ?? 1);
    const first = (Number.isInteger(page) && page >= 1 ? page - 1 : 0) * from;
    const next = Math.floor(first / to) + 1;
    if (next === 1) q.delete("page");
    else q.set("page", String(next));
    const s = q.toString();
    return path + (s ? `?${s}` : "");
}

/** The iron man modes by number, as the hiscores name them (IronmanMode.java:4-7). */
export const IRON_MODES: Partial<Record<number, {name: string; tag: string}>> = {
    1: {name: "Ironman", tag: "IM"},
    2: {name: "Ultimate", tag: "UIM"},
    3: {name: "Hardcore", tag: "HCIM"},
};

/** How many page links a pager shows past {@link PAGE_SLOTS} pages: always as many, so its links never move. */
export const PAGE_SLOTS = 7;

/**
 * The page links of page `page` of `pages`, null a gap: every page while there are {@link PAGE_SLOTS} or fewer, else
 * always that many, the first and the last and the page with its neighbours, a gap standing for those between.
 */
export function pageLinks(page: number, pages: number): (number | null)[] {
    const range = (from: number, to: number) => Array.from({length: to - from + 1}, (_, i) => from + i);
    if (pages <= PAGE_SLOTS) return range(1, pages);
    if (page <= 4) return [...range(1, 5), null, pages];
    if (page >= pages - 3) return [1, null, ...range(pages - 4, pages)];
    return [1, null, page - 1, page, page + 1, null, pages];
}

/** A realm's experience rates as one figure: "×5" when both are, else each; null while either is not known. */
export function xpRate(combat: number | null, skilling: number | null): {value: string; label: string} | null {
    if (combat == null || skilling == null) return null;
    const x = (r: number) => `×${Number.isInteger(r) ? r : r.toFixed(1)}`;
    if (combat === skilling) return {value: x(combat), label: "XP"};
    return {value: `${x(combat)} / ${x(skilling)}`, label: "combat / skill XP"};
}

/**
 * What a world's name says beyond its realm and number, for a list of the realm's worlds: the name without the realm's
 * key or name and the number ("Kimchi 1001" says nothing more); null when nothing is left.
 */
export function worldNameExtra(name: string, world: number, realm: {key: string; name: string}): string | null {
    let rest = name.trim();
    for (const drop of [realm.name, realm.key]) {
        if (drop && rest.toLowerCase().startsWith(drop.toLowerCase())) rest = rest.slice(drop.length);
    }
    rest = rest.replace(new RegExp(`\\b${world}\\b`), "").replace(/^[\s\-:·#]+|[\s\-:·#]+$/g, "");
    return rest === "" ? null : rest;
}

/** A sign-in's code as typed or pasted: its letters and digits, in capitals; spaces, dashes and the rest dropped. */
export function codeChars(typed: string): string[] {
    return typed.toUpperCase().match(/[A-Z0-9]/g) ?? [];
}

/** A small page's section's anchor, its heading's words lower-cased and joined by `-`: `/faq#is-it-free`. */
export const anchorOf = (heading: string): string =>
    heading
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "");

/**
 * A link's attributes by where it leads: a path of the site's opens in the page (`follow`); anything else in a new tab,
 * as the site's other links out do.
 */
export const linkAttrs = (href: string): {target?: "_blank"; rel?: string} =>
    href.startsWith("/") ? {} : {target: "_blank", rel: "noopener noreferrer"};

export type AuctionSort = "item" | "amount" | "each" | "price" | "seller";

/** The game's sorts (AuctionHouse.java's comparator): by name, price, price each; and by amount and seller. */
export const AUCTION_COLUMNS: SortColumn<AuctionSort>[] = [
    {key: "item", label: "Item"},
    {key: "amount", label: "Amount", right: true, desc: true},
    {key: "each", label: "Each", right: true},
    {key: "price", label: "Price", right: true},
    {key: "seller", label: "Seller"},
];

/** The game's first sort, "Price Down": the cheapest listing first. */
export const AUCTIONS_FIRST: Sort<AuctionSort> = {by: "price", desc: false};

/** A listing's price for each, as the game's auction house shows it: the price over the amount, rounded down. */
export const each = (l: Pick<AuctionListing, "price" | "amount">): number =>
    l.price > 0 && l.amount > 0 ? Math.floor(l.price / l.amount) : 0;

/** The listings whose item's name holds `typed`, in `sort`'s order, the order listed breaking ties. */
export function shownListings(
    listings: readonly AuctionListing[],
    name: (item: number) => string,
    typed: string,
    sort: Sort<AuctionSort>,
): AuctionListing[] {
    const q = typed.trim().toLowerCase();
    const rows = listings.map((l, i) => ({l, i})).filter(({l}) => q === "" || name(l.item).toLowerCase().includes(q));
    const key = (l: AuctionListing): number | string => {
        switch (sort.by) {
            case "item":
                return name(l.item).toLowerCase();
            case "amount":
                return l.amount;
            case "each":
                return each(l);
            case "price":
                return l.price;
            case "seller":
                return l.seller.toLowerCase();
        }
    };
    rows.sort((a, b) => {
        const x = key(a.l);
        const y = key(b.l);
        const c = x < y ? -1 : x > y ? 1 : 0;
        return (sort.desc ? -c : c) || a.i - b.i;
    });
    return rows.map((r) => r.l);
}

/** The map's floors as its address names them, by floor number. */
export const FLOOR_KEYS = ["ground", "floor1", "floor2", "underground"] as const;

/** The full map in 3D on what a realm card's frame shows: its world, its floor and its camera. */
export function cardMapHref(view: CardMapView): string {
    const p = new URLSearchParams({world: String(view.world)});
    for (const k of ["x", "z", "zoom", "yaw", "pitch"] as const) p.set(k, String(view[k]));
    p.set("floor", FLOOR_KEYS[view.floor] ?? FLOOR_KEYS[0]);
    return `/map?${p.toString()}`;
}
