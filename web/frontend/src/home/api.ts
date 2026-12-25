import type {FloorsResponse} from "@rsc-map-renderer/livemap/api.ts";
import {gameUrl, noteAnswer} from "../pageState";
import type {ClientFlags} from "../world/stock/model";

/** The website's routes the home page reads and writes (docs/2026-11-27-users-and-accounts.md, docs/web-frontend.md). */

export interface Realm {
    key: string;
    name: string;
    /** Where its assets are served: its floors and sprites. */
    root: string;
    /** Whether its 3D world is baked. */
    baked: boolean;
    worlds: number[];
    /** The conf's flags the stock game GUI draws by; absent where the website has no conf for the realm. */
    client?: ClientFlags;
}

export interface World {
    world: number;
    realm: string;
    name: string;
    live: boolean;
    /** The public's count; null while the world's feed is not read. */
    players: number | null;
    /** Whether it is at its capacity: a login there is refused as a full world. */
    full: boolean;
    /** The game tick's length, ms; null when the feed does not say. */
    tickMs: number | null;
    /** The recent ticks' time on the game thread; null without one. */
    tick: {p50Ms: number; p95Ms: number} | null;
    /** Whether the browser client may play it. */
    browser: boolean;
    /** Whether the website has yet to hear from its feed since it started: live or not, its count still to come. */
    pending: boolean;
}

/** A character of an account's: the account's name and its realm name it. */
export interface Character {
    realm: string;
    totalLevel: number;
    combatLevel: number;
    questPoints: number;
    online: {world: number; worldName: string} | null;
    lastSeenMs: number;
    /** The world it is on, else its last session's; null for none. */
    lastWorld: number | null;
}

export interface Account {
    name: string;
    createdMs: number;
    characters: Character[];
}

export interface Login {
    provider: string;
    subject: string;
    username: string;
    displayName: string;
    avatar: string;
    linkedMs: number;
    lastUsedMs: number;
}

export interface User {
    /** The user's handle, which the staff pages name users by: a staff session's alone, the only one they open for. */
    handle?: string;
    label: string;
    rank: number;
    groupName: string;
    /** -1 for good, 0 for none, else until when (ms). */
    bannedUntil: number;
    banReason: string | null;
    muteExpires: number;
    globalMute: number;
    createdMs: number;
    /** Its characters logged in now, by realm, and how many may be in each realm. */
    onlineLimit: {online: Record<string, number>; limit: number; override: number | null};
    /** When it may make its next account (ms); 0 now. */
    nextCreateMs: number;
    logins: Login[];
    accounts: Account[];
}

export interface Me {
    user: User;
    /** No account yet: the first is made before the rest of the user's own pages and routes answer. */
    needsFirstCharacter: boolean;
    /** `capabilities`: the staff capabilities its group holds (`StaffRules`), none for a player. */
    session: {via: string; staff: boolean; capabilities: string[]; expiresMs: number};
}

/** One of the user's website sessions (`/api/me/sessions`). */
export interface WebSession {
    id: string;
    createdMs: number;
    lastSeenMs: number;
    expiresMs: number;
    peer: string;
    userAgent: string;
    via: string;
    /** An operator session's label; null for any other. */
    label: string | null;
}

/** One of the user's launcher or runner sessions (docs/launcher.md §4.1). */
export interface LauncherSession {
    /** Its handle. */
    id: string;
    kind: "launcher" | "runner";
    label: string;
    createdMs: number;
    lastUsedMs: number;
    lastIp: string;
}

export interface GameSession {
    loginMs: number;
    logoutMs: number;
    ended: string;
    account: string;
    realm: string;
    world: number;
    ip: string;
    client: string;
}

/** A stack of items: the item, how many, whether a bank note, and whether worn where it lies. */
export interface Stack {
    id: number;
    amount: number;
    noted: boolean;
    worn: boolean;
}

/** A character of the user's in full (`/api/me/characters/{realm}/{name}`): its skills in the world's order, xp whole. */
export interface CharacterDetail {
    account: string;
    realm: string;
    skillCur: number[];
    skillMax: number[];
    skillXp: number[];
    combatLevel: number;
    questPoints: number;
    /** The client's percent. */
    fatigue: number;
    inventory: Stack[];
    bank: Stack[];
    /** The equipment tab's items, then the inventory's worn ones. */
    worn: Stack[];
    x: number;
    y: number;
}

/** A row of a hiscores table: `value` whole experience, or kills on an NPC's table; `level` 0 on one. */
export interface HiscoreRow {
    rank: number;
    account: string;
    level: number;
    value: number;
    /** The iron man mode: 0 none, 1 Ironman, 2 Ultimate, 3 Hardcore. */
    iron: number;
}

/** A page of a realm's hiscores table (`/api/hiscores/{realm}`). */
export interface HiscorePage {
    rows: HiscoreRow[];
    total: number;
    page: number;
    pages: number;
    perPage: number;
    /** The searched name's rank; null for none, or not in the table. */
    found: number | null;
}

/** A character's place in one hiscores table: its rank, null where the table does not list it. */
export interface HiscoreStanding {
    rank: number | null;
    level: number;
    value: number;
}

/** A character's place in one NPC's table: the NPC's id, its rank and its kills. */
export interface NpcStanding {
    npc: number;
    rank: number;
    value: number;
}

/**
 * A character on a realm's hiscores (`/api/hiscores/{realm}/{name}`): Overall, each skill in the world's order, every
 * NPC's kills (level 0), and each NPC's table that lists it.
 */
export interface HiscoreCharacter {
    account: string;
    iron: number;
    overall: HiscoreStanding;
    skills: HiscoreStanding[];
    npcs: HiscoreStanding;
    kills: NpcStanding[];
}

export const fetchHiscoreCharacter = (realm: string, name: string) =>
    json<HiscoreCharacter>(`/api/hiscores/${encodeURIComponent(realm)}/${encodeURIComponent(name)}`);

/** A hiscores table, as `/api/hiscores/{realm}` takes it. */
export type HiscoreTable = "overall" | "npcs" | `skill:${number}` | `npc:${number}`;

export interface Provider {
    id: string;
    name: string;
    start: string;
}

export type Floors = FloorsResponse;

/**
 * An answer the page could not use: its status (0 for none), the website's error code, when it gave one, and its
 * `Retry-After` (ms), when it gave one.
 */
export class ApiError extends Error {
    readonly status: number;
    readonly code: string;
    readonly retryAfterMs: number | null;

    constructor(status: number, code: string, message: string, retryAfterMs: number | null = null) {
        super(message);
        this.status = status;
        this.code = code;
        this.retryAfterMs = retryAfterMs;
    }
}

export async function json<T>(path: string, init?: RequestInit): Promise<T> {
    let r: Response;
    try {
        const headers = new Headers(init?.headers);
        headers.set("Accept", "application/json");
        r = await fetch(path, {...init, headers});
    } catch (e) {
        throw new ApiError(0, "unreachable", String(e));
    }
    noteAnswer(r);
    if (!r.ok) {
        let code = "";
        let message = `${path} → ${r.status}`;
        try {
            const body = (await r.json()) as {error?: string; message?: string};
            code = body.error ?? "";
            message = body.message ?? message;
        } catch {
            // no body
        }
        const retry = Number(r.headers.get("Retry-After") ?? NaN);
        throw new ApiError(r.status, code, message, Number.isFinite(retry) ? retry * 1000 : null);
    }
    return (await r.json()) as T;
}

function write<T>(method: string, path: string, body: unknown): Promise<T> {
    return json<T>(path, {method, headers: {"Content-Type": "application/json"}, body: JSON.stringify(body)});
}

export const fetchRealms = () => json<Realm[]>("/api/realms");
export const fetchWorlds = () => json<World[]>(gameUrl("/api/worlds"));
/** How often a page showing the worlds asks for them again. */
export const WORLDS_EVERY_MS = 5000;
/**
 * A realm card's shot (each realm's in `/api/realms/players`), one for every viewer at a time: the public's count over
 * the realm (null while none of its worlds is live) and its 3D card's frame of now.
 */
export interface RealmShot {
    /** The realm's busiest live world, whose crowds the 3D card shows; null while none is live. */
    world: number | null;
    count: number | null;
    /** The realm's 3D card's frame of now (`/api/realms/<realm>/card3d/<frame>.jpg`); null while it has none. */
    frame: number | null;
    /** Where the 3D map shows that frame; null with no frame. */
    view: CardMapView | null;
}
/**
 * Where the 3D map shows a realm card's frame: the world its crowd is of, the tile its camera looks at (`z` the floor's
 * own, both to a tenth), the floor (0 ground, 1 and 2 upstairs, 3 underground), the tiles it shows top to bottom and
 * its angle, in degrees.
 */
export interface CardMapView {
    world: number;
    x: number;
    z: number;
    floor: number;
    zoom: number;
    yaw: number;
    pitch: number;
}
export const fetchRealmShots = (init?: RequestInit) =>
    json<Record<string, RealmShot>>(gameUrl("/api/realms/players"), init);
export const fetchFloors = (root: string) => json<Floors>(`${root}/api/map/floors`);
export function fetchHiscores(
    realm: string,
    q: {table: HiscoreTable; mode: number; page: number; per: number; name: string | null},
): Promise<HiscorePage> {
    const p = new URLSearchParams({table: q.table, mode: String(q.mode), page: String(q.page), per: String(q.per)});
    if (q.name) p.set("name", q.name);
    return json<HiscorePage>(`/api/hiscores/${encodeURIComponent(realm)}?${p.toString()}`);
}
/** A realm in figures (`/api/activity`). */
export interface RealmFigures {
    realm: string;
    /** Its characters that played in the last 48 hours. */
    recent: number;
    characters: number;
    /** When its longest-running live world started; null while none is up. */
    upSinceMs: number | null;
    combatXpRate: number | null;
    skillingXpRate: number | null;
}
export interface Activity {
    realms: RealmFigures[];
    windowMs: number;
}
export const fetchActivity = () => json<Activity>("/api/activity");
/** A realm as the site knows it from its start (`/api/site`): its card's label, and its conf's facts. */
export interface SiteRealm {
    realm: string;
    label: string | null;
    /** Where a click on the label leads, a path of the site's or an https URL; null, the label is plain. */
    labelHref: string | null;
    tickMs: number;
    skills: number;
    /** The iron man modes the realm's characters may play (1 Ironman, 2 Ultimate, 3 Hardcore). */
    modes: number[];
    combatXpRate: number;
    skillingXpRate: number;
    /** Whether the realm's worlds take the authentic clients (its conf has no custom sprites). */
    authenticClients: boolean;
    /** Whether the realm has the auction house (`spawn_auction_npcs`). */
    auctionHouse: boolean;
}
export interface SiteFacts {
    providers: Provider[];
    /** How many characters a user may have logged in in each realm. */
    onlineLimit: number;
    realms: SiteRealm[];
}
export const fetchSite = () => json<SiteFacts>("/api/site");
/** A listing of a realm's auction house as players see it: `price` the whole listing's, `handle` its name for staff. */
export interface AuctionListing {
    handle: string;
    item: number;
    amount: number;
    price: number;
    seller: string;
}
export const fetchAuctions = (realm: string) =>
    json<{listings: AuctionListing[]}>(`/api/auctions/${encodeURIComponent(realm)}`);
/** How often the auction house page reads its listings again while shown. */
export const AUCTIONS_EVERY_MS = 15_000;
export const fetchMe = () => json<Me>("/api/me");
export const fetchHistory = () => json<{sessions: GameSession[]}>("/api/me/history?limit=20");
export const fetchCharacter = (realm: string, account: string) =>
    json<CharacterDetail>(`/api/me/characters/${encodeURIComponent(realm)}/${encodeURIComponent(account)}`);
export const checkName = (name: string) =>
    json<{name: string; available: boolean; code: string | null; reason: string | null}>(
        `/api/names/${encodeURIComponent(name)}`,
    );
export const createAccount = (name: string) => write<Account>("POST", "/api/accounts", {name});
/** A sign-in's user code, typed: looked up, or approved; the address that asked and how many seconds ago. */
export const linkCode = (userCode: string, approve: boolean) =>
    write<{label: string; ip: string; ageSeconds: number}>("POST", "/api/launcher/link", {userCode, approve});
/** A sign-in's user code refused, which spends it: the launcher or runner polling stops. */
export const denyCode = (userCode: string) => write<object>("POST", "/api/launcher/deny", {userCode});
export const fetchSessions = () =>
    json<{current: string; sessions: WebSession[]; launchers: LauncherSession[]}>("/api/me/sessions");
export const revokeWebSession = (id: string) =>
    write<unknown>("POST", `/api/me/sessions/${encodeURIComponent(id)}/revoke`, {});
export const revokeLauncherSession = (id: string) =>
    write<unknown>("POST", `/api/me/launchers/${encodeURIComponent(id)}/revoke`, {});
export const logout = () => write<unknown>("POST", "/api/auth/logout", {});
/** The invite code for this browser's held first sign-in: where to go, the sign-in's outcome on it. */
export const sendInvite = (code: string) => write<{to: string}>("POST", "/api/auth/oauth/invite", {code});
export const logoutEverywhere = () => write<{ended: number}>("POST", "/api/me/logout-everywhere", {});

/** Where the floor's image is, of the realm whose assets are under `root`. */
export const floorImage = (root: string, floor = 0) => `${root}/api/map/floor/${floor}.public.png`;
export const floorWalls = (root: string, floor = 0) => `${root}/api/map/floor/${floor}.walls-lines.public.png`;
/** A staff member's delete of an auction listing as it stands: pending (202) until a world of the realm makes or refuses it. */
export interface AuctionDelete {
    id: string;
    status: "pending" | "applied" | "refused";
    line: string | null;
    world: number | null;
    issuer: string;
    atMs: number;
}
export const sendAuctionDelete = (realm: string, id: string, listing: string) =>
    write<AuctionDelete>("POST", `/api/staff/auctions/${encodeURIComponent(realm)}/deletes`, {id, listing});
export const fetchAuctionDelete = (id: string) =>
    json<AuctionDelete>(`/api/staff/auctions/deletes/${encodeURIComponent(id)}`);
