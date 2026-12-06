import type {Sort, SortColumn} from "../home/logic";
import type {AuditFilter, IpHeld, PlayerAccount, PlayerCharacter, StaffRow} from "./api";

/** Keys of a staff row's detail its line leaves out: the session's id and the address, which every staff read has. */
const QUIET = new Set(["session", "peer", "op", "args"]);

function value(v: unknown): string {
    if (v == null) return "—";
    if (typeof v === "string") return v;
    if (typeof v === "number" || typeof v === "boolean") return String(v);
    return JSON.stringify(v);
}

/**
 * A staff row's raw detail on one line, behind its plain line's expander: a staff read's operation and its arguments,
 * then the rest, `key value` each, the session and the address left out.
 */
export function detailText(row: Pick<StaffRow, "action" | "detail">): string {
    const d = row.detail ?? {};
    const parts: string[] = [];
    if (typeof d.op === "string") parts.push(d.op);
    if (d.args && typeof d.args === "object") {
        for (const [k, v] of Object.entries(d.args as Record<string, unknown>)) parts.push(`${k} ${value(v)}`);
    }
    for (const [k, v] of Object.entries(d)) {
        if (!QUIET.has(k)) parts.push(`${k} ${value(v)}`);
    }
    return parts.join(" · ");
}

/** Upstream's groups (Group.java:8-16), senior first. */
export const GROUPS: readonly {id: number; name: string}[] = [
    {id: 0, name: "Owner"},
    {id: 1, name: "Admin"},
    {id: 2, name: "Super Moderator"},
    {id: 3, name: "Moderator"},
    {id: 5, name: "Developer"},
    {id: 7, name: "Event"},
    {id: 8, name: "Player Moderator"},
    {id: 9, name: "Tester"},
    {id: 10, name: "User"},
];

/**
 * The groups a viewer of group `viewer` may give a user of group `target`: those below the viewer's own, and none
 * unless the user is below it too (`::setgroup`'s rule, Event.java:1037).
 */
export function givableGroups(viewer: number, target: number): {id: number; name: string}[] {
    return viewer < target ? GROUPS.filter((g) => g.id > viewer) : [];
}

export const NO_FILTER: AuditFilter = {issuer: "", account: "", actions: [], routine: false, from: "", to: ""};

const DAY = /^\d{4}-\d{2}-\d{2}$/;

/** The audit's filters in a page's query. */
export function readAudit(search: string): AuditFilter {
    const q = new URLSearchParams(search);
    const day = (k: string) => {
        const v = q.get(k) ?? "";
        return DAY.test(v) ? v : "";
    };
    return {
        issuer: q.get("issuer") ?? "",
        account: q.get("account") ?? "",
        actions: [...new Set(q.getAll("action").filter((a) => a.trim() !== ""))],
        routine: q.get("routine") === "1",
        from: day("from"),
        to: day("to"),
    };
}

/** The audit page's address for `f` in `sort`, the empty filters and the first order left out. */
export function auditHref(f: AuditFilter, sort: Sort<ActionSort> = ACTIONS_FIRST): string {
    const q = new URLSearchParams();
    for (const k of ["issuer", "account", "from", "to"] as const) {
        const v = f[k].trim();
        if (v !== "") q.set(k, v);
    }
    for (const a of f.actions) q.append("action", a);
    if (f.routine) q.set("routine", "1");
    setSort(q, sort, ACTIONS_FIRST);
    const s = q.toString();
    return `/staff/audit${s ? `?${s}` : ""}`;
}

/** A UTC day's start (ms), or the next day's for `end`; null for none. */
export function dayMs(day: string, end = false): number | null {
    if (!DAY.test(day)) return null;
    const ms = Date.parse(`${day}T00:00:00Z`);
    return Number.isNaN(ms) ? null : ms + (end ? 86_400_000 : 0);
}

/** A ban's or mute's end as the page says it: "for good", the time, or null when none is in force. */
export function until(ms: number, now: number): {forGood: boolean; at: number} | null {
    if (ms === -1) return {forGood: true, at: 0};
    return ms > now ? {forGood: false, at: ms} : null;
}

/** A ban's or mute's lengths offered, in minutes, -1 for good. */
export const DURATIONS: readonly {minutes: number; label: string}[] = [
    {minutes: 60, label: "1 hour"},
    {minutes: 1440, label: "1 day"},
    {minutes: 10080, label: "1 week"},
    {minutes: 43200, label: "30 days"},
    {minutes: -1, label: "For good"},
];

/** Upstream's `isMod`: Moderator and every group senior to it (Player.java:2006-2008). */
export function isMod(group: number): boolean {
    return group >= 0 && group <= 3;
}

/**
 * The lengths a viewer of group `viewer` may ban or mute for: below Moderator, none for good and none past a week
 * (Moderator.java:1226-1239, PlayerModerator.java:442-452).
 */
export function durations(viewer: number): {minutes: number; label: string}[] {
    return DURATIONS.filter((d) => isMod(viewer) || (d.minutes > 0 && d.minutes <= 10080));
}

/** Upstream's `isAdmin`: Admin and Owner (Player.java:1998-2000). */
export function isAdmin(group: number): boolean {
    return group === 0 || group === 1;
}

/**
 * The lengths a viewer of group `viewer` may IP ban or mute for: below Admin, none for good and none past a day
 * (SuperModerator.java:540-553, :644-655).
 */
export function ipDurations(viewer: number): {minutes: number; label: string}[] {
    return DURATIONS.filter((d) => isAdmin(viewer) || (d.minutes > 0 && d.minutes <= 1440));
}

/** A length past ten years is for good, as the server takes it (`Users.FOR_GOOD_PAST`). */
export const FOR_GOOD_PAST = 10 * 365 * 1440;

/** `minutes` as the server takes it: any past {@link FOR_GOOD_PAST} for good (-1). */
export function forGood(minutes: number | null): number | null {
    return minutes != null && minutes > FOR_GOOD_PAST ? -1 : minutes;
}

/** A custom length's minutes as typed: a whole number of at least one, else null. */
export function customMinutes(typed: string): number | null {
    if (!/^\d+$/.test(typed.trim())) return null;
    const m = Number(typed.trim());
    return m >= 1 && Number.isSafeInteger(m) ? m : null;
}

/**
 * Whether a viewer of group `viewer` may ban or mute a user of group `target`: a player, or a staff rank below the
 * viewer's own (Moderator.java:1240-1245, PlayerModerator.java:409-412).
 */
export function maySanction(viewer: number, target: number): boolean {
    return target === 10 || viewer < target;
}

/**
 * The characters page's address: the realm, the start of an account's name where one is given, those online alone where
 * asked, and the order.
 */
export function charactersHref(
    realm: string,
    q: string,
    sort: Sort<CharacterSort> = CHARACTERS_FIRST,
    online = false,
): string {
    const p = new URLSearchParams({realm});
    if (q.trim() !== "") p.set("q", q.trim());
    if (online) p.set("online", "1");
    setSort(p, sort, CHARACTERS_FIRST);
    return `/staff/characters?${p.toString()}`;
}

/** The logins page's address, with the start of a login's name where one is given, and the order. */
export function loginsHref(q: string, sort: Sort<LoginSort> = LOGINS_FIRST): string {
    const p = new URLSearchParams();
    if (q.trim() !== "") p.set("q", q.trim());
    setSort(p, sort, LOGINS_FIRST);
    const s = p.toString();
    return `/staff/logins${s ? `?${s}` : ""}`;
}

/** A player's page, by an account's name or the user's handle, showing `realm`'s characters where one is named. */
export function playerHref(by: {account: string} | {user: string}, realm: string | null): string {
    const base = "account" in by ? `/staff/p/${encodeURIComponent(by.account)}` : `/staff/u/${by.user}`;
    return realm == null ? base : `${base}?${new URLSearchParams({realm}).toString()}`;
}

// ---- the tables' orders ----

/** A page's order in its address: `sort`, the column, and `desc`, the way, both left out for the table's first. */
function setSort<K extends string>(q: URLSearchParams, sort: Sort<K>, first: Sort<K>): void {
    if (sort.by === first.by && sort.desc === first.desc) return;
    q.set("sort", sort.by);
    q.set("desc", String(sort.desc));
}

/** A page's order from its address: a column of `columns`, else `first`; its way as given, else the column's first. */
export function readSort<K extends string>(search: string, columns: readonly SortColumn<K>[], first: Sort<K>): Sort<K> {
    const q = new URLSearchParams(search);
    const c = columns.find((x) => x.key === q.get("sort"));
    if (!c) return first;
    const desc = q.get("desc");
    return {by: c.key, desc: desc === "true" ? true : desc === "false" ? false : (c.desc ?? false)};
}

/** An order as the staff routes take it. */
export const sortParams = <K extends string>(sort: Sort<K>) => ({sort: sort.by, desc: String(sort.desc)});

export type CharacterSort = "account" | "user" | "rank" | "combat" | "created" | "login" | "world" | "ip";

/**
 * A realm's characters' columns (StaffReads.characterColumns), the address's for those who see addresses alone; by
 * world, those online by their world, then the rest by their last session's.
 */
export const characterColumns = (ips: boolean): SortColumn<CharacterSort>[] => [
    {key: "account", label: "Account"},
    {key: "user", label: "User"},
    {key: "rank", label: "Rank"},
    {key: "combat", label: "Combat", right: true, desc: true},
    {key: "created", label: "Created", desc: true},
    {key: "login", label: "Last login", desc: true},
    {key: "world", label: "World", right: true},
    ...(ips ? [{key: "ip" as const, label: "IP", right: true}] : []),
];

/** A realm's characters until a heading is clicked: newest made first. */
export const CHARACTERS_FIRST: Sort<CharacterSort> = {by: "created", desc: true};

export type LoginSort = "provider" | "login" | "user" | "created" | "used";

/** The logins' columns (StaffReads.LOGINS). */
export const LOGIN_COLUMNS: SortColumn<LoginSort>[] = [
    {key: "user", label: "User"},
    {key: "login", label: "Login"},
    {key: "provider", label: "Provider"},
    {key: "created", label: "Created", desc: true},
    {key: "used", label: "Last used", desc: true},
];

/** The logins until a heading is clicked: newest linked first. */
export const LOGINS_FIRST: Sort<LoginSort> = {by: "created", desc: true};

export type ActionSort = "when" | "action" | "by" | "account" | "world";

/** Staff rows' columns (StaffReads.STAFF_ROWS), the detail's apart: it does not sort. */
export const ACTION_COLUMNS: SortColumn<ActionSort>[] = [
    {key: "when", label: "When", desc: true},
    {key: "action", label: "Action"},
    {key: "by", label: "By"},
    {key: "account", label: "Account"},
    {key: "world", label: "World", right: true},
];

/** Staff rows until a heading is clicked: newest first. */
export const ACTIONS_FIRST: Sort<ActionSort> = {by: "when", desc: true};

export type SessionSort = "login" | "account" | "world" | "lasted" | "end" | "client" | "ip";

/** A user's sessions' columns (LoginHistoryReads.USER_SESSIONS), the address's for those who see addresses alone. */
export const sessionColumns = (ips: boolean): SortColumn<SessionSort>[] => [
    {key: "login", label: "Login", desc: true},
    {key: "account", label: "Account"},
    {key: "world", label: "World", right: true},
    {key: "lasted", label: "Lasted", right: true, desc: true},
    {key: "end", label: "End"},
    {key: "client", label: "Client"},
    ...(ips ? [{key: "ip" as const, label: "IP", right: true}] : []),
];

/** A user's sessions until a heading is clicked: newest first. */
export const SESSIONS_FIRST: Sort<SessionSort> = {by: "login", desc: true};

export type HandoverSort = "when" | "gave" | "with" | "item" | "amount" | "cause" | "world";

/** A character's hand-overs' columns; by way, those given first. */
export const HANDOVER_COLUMNS: SortColumn<HandoverSort>[] = [
    {key: "when", label: "When", desc: true},
    {key: "gave", label: "Way", desc: true},
    {key: "with", label: "With"},
    {key: "item", label: "Item"},
    {key: "amount", label: "Amount", right: true, desc: true},
    {key: "cause", label: "Cause"},
    {key: "world", label: "World", right: true},
];

/** A character's hand-overs until a heading is clicked: the newest first. */
export const HANDOVERS_FIRST: Sort<HandoverSort> = {by: "when", desc: true};

/**
 * A key of a row's column for a table sorted here, in parts compared in turn: a number or a text, or null for empty,
 * which is last the column's first way and first the other way round, as the routes' orders have it.
 */
type Part = number | string | null;

/**
 * `rows` in `sort`'s order by `keys`, each column's first way from `columns`, a tie by `tie`; the whole order the other
 * way round when reversed, as the routes' are.
 */
function sorted<T, K extends string>(
    rows: readonly T[],
    sort: Sort<K>,
    columns: readonly SortColumn<K>[],
    keys: Record<K, (r: T) => Part[]>,
    tie: (r: T) => Part[],
): T[] {
    const firstDesc = columns.find((c) => c.key === sort.by)?.desc ?? false;
    const parts = (a: Part[], b: Part[], emptyHigh: boolean) => {
        for (let i = 0; i < Math.max(a.length, b.length); i++) {
            const x = a[i] ?? null;
            const y = b[i] ?? null;
            if (x === null || y === null) {
                if (x === y) continue;
                return (x === null) === emptyHigh ? 1 : -1;
            }
            const d =
                typeof x === "number" && typeof y === "number"
                    ? Math.sign(x - y)
                    : String(x).localeCompare(String(y), undefined, {sensitivity: "base"});
            if (d !== 0) return d;
        }
        return 0;
    };
    const way = sort.desc ? -1 : 1;
    return [...rows].sort(
        (a, b) => way * (parts(keys[sort.by](a), keys[sort.by](b), !firstDesc) || parts(tie(a), tie(b), !firstDesc)),
    );
}

/** An address as `inet` orders it: IPv4 before IPv6, each by its value; null for one that is not an address. */
export function ipKey(host: string | null): string | null {
    if (host == null) return null;
    const v4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
    if (v4) {
        const b = v4.slice(1).map(Number);
        return b.every((x) => x <= 255) ? "4" + b.map((x) => x.toString(16).padStart(2, "0")).join("") : null;
    }
    if (!/^[0-9a-f:]+$/i.test(host) || host.split("::").length > 2) return null;
    const [head, tail] = host.includes("::") ? host.split("::") : [host, null];
    const groups = (s: string) => (s === "" ? [] : s.split(":"));
    const h = groups(head);
    const t = tail == null ? [] : groups(tail);
    const all = tail == null ? h : [...h, ...Array<string>(8 - h.length - t.length).fill("0"), ...t];
    if (all.length !== 8 || all.some((g) => g.length < 1 || g.length > 4)) return null;
    return "6" + all.map((g) => g.toLowerCase().padStart(4, "0")).join("");
}

export type AccountSort = "account" | "combat" | "total" | "qp" | "world" | "seen" | "tile" | "ip";

/** A player's accounts' columns, the tile's and the address's where shown. */
export const accountColumns = (tiles: boolean, ips: boolean): SortColumn<AccountSort>[] => [
    {key: "account", label: "Account"},
    {key: "combat", label: "Combat", right: true, desc: true},
    {key: "total", label: "Total", right: true, desc: true},
    {key: "qp", label: "QP", right: true, desc: true},
    {key: "world", label: "World", right: true},
    {key: "seen", label: "Seen", right: true, desc: true},
    ...(tiles ? [{key: "tile" as const, label: "Tile", right: true}] : []),
    ...(ips ? [{key: "ip" as const, label: "IP", right: true}] : []),
];

/** A player's accounts until a heading is clicked: by name, A to Z. */
export const ACCOUNTS_FIRST: Sort<AccountSort> = {by: "account", desc: false};

/**
 * A player's accounts, each with its character in the realm shown (null for none), in `sort`'s order: by world, those
 * online by their world, then the rest by their last session's, then those with none, each by name; by seen, those
 * online the latest; a tie by name.
 */
export function sortAccounts<T extends {a: PlayerAccount; c: PlayerCharacter | null}>(
    rows: readonly T[],
    sort: Sort<AccountSort>,
): T[] {
    const n = (v: number | null | undefined) => v ?? null;
    const keys: Record<AccountSort, (r: T) => Part[]> = {
        account: (r) => [r.a.name],
        combat: (r) => [r.c == null || r.c.combatLevel === 0 ? null : r.c.combatLevel],
        total: (r) => [n(r.c?.totalLevel)],
        qp: (r) => [n(r.c?.questPoints)],
        world: (r) =>
            r.c?.online
                ? [0, r.c.online.world, r.a.name]
                : r.c?.lastWorld != null
                  ? [1, r.c.lastWorld, r.a.name]
                  : [2, 0, r.a.name],
        seen: (r) => [r.c == null ? null : r.c.online ? Number.MAX_VALUE : r.c.lastSeenMs],
        tile: (r) => (r.c?.x == null ? [null] : [r.c.x, r.c.y]),
        ip: (r) => [ipKey(r.c?.lastIp ?? null)],
    };
    return sorted(rows, sort, accountColumns(true, true), keys, (r) => [r.a.name]);
}

export type HeldSort = "ip" | "until";

/** The IP bans' and mutes' columns: the address, and the end, for good the latest. */
export const HELD_COLUMNS: SortColumn<HeldSort>[] = [
    {key: "ip", label: "IP"},
    {key: "until", label: "Until", desc: true},
];

/** The hosts held until a heading is clicked: by address. */
export const HELD_FIRST: Sort<HeldSort> = {by: "ip", desc: false};

/** Hosts held in `sort`'s order; a tie, or a host hidden, by the order they came in. */
export function sortHeld(rows: readonly IpHeld[], sort: Sort<HeldSort>): IpHeld[] {
    const at = new Map(rows.map((r, i) => [r, i]));
    const keys: Record<HeldSort, (r: IpHeld) => Part[]> = {
        ip: (r) => [ipKey(r.host)],
        until: (r) => [r.until === -1 ? Number.MAX_VALUE : r.until],
    };
    return sorted(rows, sort, HELD_COLUMNS, keys, (r) => [at.get(r) ?? 0]);
}

/** A character's staff page: its realm, then its account's name. */
export function characterHref(realm: string, account: string): string {
    return `/staff/c/${encodeURIComponent(realm)}/${encodeURIComponent(account)}`;
}

/** How many tiles the map shows top to bottom following a character: a close-up of it. */
const FOLLOW_ZOOM = 40;

/**
 * The world map following a character: its world, the character by name, followed; the camera close over `at` (its
 * tile, `z` the map's) while it is known, and over wherever the map opens while not.
 */
export function followHref(world: number, account: string, at: {x: number; z: number} | null): string {
    return `/map?${followAddress(world, account, at).toString()}`;
}

/**
 * {@link followHref}'s query, the address the page's own map opens on; `offline`, on the character's ghost at `at`,
 * drawn with `look` where known.
 */
export function followAddress(
    world: number,
    account: string,
    at: {x: number; z: number} | null,
    offline = false,
    look: string | null = null,
): URLSearchParams {
    const p = new URLSearchParams({world: String(world), player: account, follow: "1"});
    if (at) {
        p.set("x", String(at.x));
        p.set("z", String(at.z));
        p.set("zoom", String(FOLLOW_ZOOM));
        if (offline) p.set("offline", "1");
        if (offline && look) p.set("look", look);
    }
    return p;
}

/** The camera {@link followAddress} opens on: over `at`, close; null for none. */
export function followCamera(at: {x: number; z: number} | null): {x: number; z: number; zoom: number} | null {
    return at ? {x: at.x, z: at.z, zoom: FOLLOW_ZOOM} : null;
}

/** The map following an offline character's ghost at its saved tile, drawn with the look its save shows where known. */
export function offlineHref(world: number, account: string, at: {x: number; z: number}, look: string | null): string {
    return `/map?${followAddress(world, account, at, true, look).toString()}`;
}

export type QuestSort = "quest" | "qp" | "stage";

/** A character's quests' columns; by stage, those done first, then the furthest along. */
export const QUEST_COLUMNS: SortColumn<QuestSort>[] = [
    {key: "quest", label: "Quest"},
    {key: "qp", label: "QP", right: true, desc: true},
    {key: "stage", label: "Stage", right: true, desc: true},
];

/** A character's quests until a heading is clicked: by name. */
export const QUESTS_FIRST: Sort<QuestSort> = {by: "quest", desc: false};

/** Quests in `sort`'s order, a stage below 0 (done) above every other; a tie by name. */
export function sortQuests<T extends {name: string; questPoints: number; stage: number}>(
    rows: readonly T[],
    sort: Sort<QuestSort>,
): T[] {
    const keys: Record<QuestSort, (r: T) => Part[]> = {
        quest: (r) => [r.name],
        qp: (r) => [r.questPoints],
        stage: (r) => [r.stage < 0 ? Number.MAX_VALUE : r.stage],
    };
    return sorted(rows, sort, QUEST_COLUMNS, keys, (r) => [r.name]);
}

export type CacheSort = "key" | "type" | "value";

export const CACHE_COLUMNS: SortColumn<CacheSort>[] = [
    {key: "key", label: "Key"},
    {key: "type", label: "Type"},
    {key: "value", label: "Value", right: true},
];

/** A character's cache until a heading is clicked: by key. */
export const CACHE_FIRST: Sort<CacheSort> = {by: "key", desc: false};

/** Cache entries in `sort`'s order, a number's value as a number; a tie by key. */
export function sortCache<T extends {key: string; type: string; value: string}>(
    rows: readonly T[],
    sort: Sort<CacheSort>,
): T[] {
    const value = (r: T): Part => {
        const n = Number(r.value);
        return (r.type === "int" || r.type === "long") && Number.isFinite(n) ? n : r.value;
    };
    const keys: Record<CacheSort, (r: T) => Part[]> = {
        key: (r) => [r.key],
        type: (r) => [r.type],
        value: (r) => [value(r)],
    };
    return sorted(rows, sort, CACHE_COLUMNS, keys, (r) => [r.key]);
}

export type KillSort = "npc" | "kills";

export const KILL_COLUMNS: SortColumn<KillSort>[] = [
    {key: "npc", label: "NPC"},
    {key: "kills", label: "Kills", right: true, desc: true},
];

/** A character's kills until a heading is clicked: the most first. */
export const KILLS_FIRST: Sort<KillSort> = {by: "kills", desc: true};

/** Kills by NPC in `sort`'s order, each NPC by `name`; a tie by name. */
export function sortKills<T extends {npc: number; count: number}>(
    rows: readonly T[],
    sort: Sort<KillSort>,
    name: (npc: number) => string,
): T[] {
    const keys: Record<KillSort, (r: T) => Part[]> = {
        npc: (r) => [name(r.npc)],
        kills: (r) => [r.count],
    };
    return sorted(rows, sort, KILL_COLUMNS, keys, (r) => [name(r.npc)]);
}
