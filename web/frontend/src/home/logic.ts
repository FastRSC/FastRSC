import type {Account, Character, Floors, World} from "./api";

/** The home page's rules, apart from its components: sorting, filtering, health, availability and placing. */

export type WorldSort = "players" | "load" | "world";

/**
 * A live world's load: its median tick's work as a share of its tick's length, the realm's (`realmTickMs`) where the
 * world does not say its own; null while either is not known.
 */
export function worldLoad(w: World, realmTickMs: number | null = null): number | null {
    const tickMs = w.tickMs ?? realmTickMs;
    return !w.live || w.tick == null || tickMs == null || tickMs <= 0 ? null : w.tick.p50Ms / tickMs;
}

/** A load as the world list writes it: a whole percentage, "26%"; "—" for none. */
export const loadText = (load: number | null): string => (load == null ? "—" : `${Math.round(load * 100)}%`);

/** Worlds in `by`'s order, the ones not live last; a tie by number. `realmTickMs` as for {@link worldLoad}. */
export function sortWorlds(worlds: readonly World[], by: WorldSort, realmTickMs: number | null = null): World[] {
    const key: Record<WorldSort, (w: World) => number> = {
        players: (w) => -(w.players ?? -1),
        load: (w) => worldLoad(w, realmTickMs) ?? Number.MAX_VALUE,
        world: (w) => w.world,
    };
    return [...worlds].sort(
        (a, b) => Number(!a.live) - Number(!b.live) || key[by](a) - key[by](b) || a.world - b.world,
    );
}

/** A world's health by its load ({@link worldLoad}): under a quarter good, under a half slow, else bad. */
export function tickHealth(w: World, realmTickMs: number | null = null): "good" | "slow" | "bad" | "none" {
    const share = worldLoad(w, realmTickMs);
    if (share == null) return "none";
    return share < 0.25 ? "good" : share < 0.5 ? "slow" : "bad";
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

export type CharSort = "seen" | "level" | "name";

/** The rows a search, online-only and a sort leave, in that sort: online first when by last seen. */
export function filterRows(all: readonly Row[], q: string, onlineOnly: boolean, by: CharSort): Row[] {
    const needle = q.trim().toLowerCase();
    const out = all.filter(
        (c) => (!onlineOnly || c.online != null) && (needle === "" || c.account.toLowerCase().includes(needle)),
    );
    const name = (a: Row, b: Row) => a.account.localeCompare(b.account) || a.realm.localeCompare(b.realm);
    const cmp: Record<CharSort, (a: Row, b: Row) => number> = {
        name,
        level: (a, b) => b.totalLevel - a.totalLevel || name(a, b),
        seen: (a, b) =>
            Number(b.online != null) - Number(a.online != null) || seenOrMade(b) - seenOrMade(a) || name(a, b),
    };
    return out.sort(cmp[by]);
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

/**
 * The launcher's download for each system: the latest GitHub release's asset of that name (docs/launcher.md §6.1), which
 * GitHub serves; the website serves no binary.
 */
export const LAUNCHERS: Record<Os, string> = {
    linux: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz",
    windows: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.exe",
    macos: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-arm64.zip",
};

/** The launcher's download for `os`; null for none. */
export function launcherFor(os: Os | null): string | null {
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

/** What a realm card's shot shows: its tiles (`x0, z0, x1, z1`, both corners in) and the players in them, `[x, z, …]`. */
export interface ShotView {
    box: readonly number[];
    players: readonly number[];
}

/** A realm card's two maps, one over the other: what each shows, the one in front, and whether the other is to fade in. */
export interface Shots {
    slots: [ShotView | null, ShotView | null];
    front: 0 | 1;
    fading: boolean;
}

const sameBox = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

/**
 * The card's maps once `shot` comes: its players to the map showing its box, a fade not yet begun called off; else,
 * unless `hold`, the hidden map moved to it, to fade in. Held, the first box stays, a shot of another passed over.
 */
export function nextShots(s: Shots, shot: ShotView, hold: boolean): Shots {
    const front = s.slots[s.front];
    const slots: [ShotView | null, ShotView | null] = [s.slots[0], s.slots[1]];
    if (front == null || sameBox(front.box, shot.box)) {
        slots[s.front] = shot;
        return {...s, slots, fading: false};
    }
    if (hold) return s;
    slots[s.front === 0 ? 1 : 0] = shot;
    return {...s, slots, fading: true};
}

/** The card's maps once the hidden one has faded in. */
export function shotFaded(s: Shots): Shots {
    return s.fading ? {...s, front: s.front === 0 ? 1 : 0, fading: false} : s;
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
