import {json} from "../home/api";
import type {Sort} from "../home/logic";
import {
    sortParams,
    type ActionSort,
    type CharacterSort,
    type HandoverSort,
    type LoginSort,
    type SessionSort,
} from "./logic";

/** The staff routes the staff pages read (`/api/staff/*`, docs/staff-pages.md); every call is a staff row. */

export interface Online {
    world: number;
    worldName: string;
}

/** A provider login: its subject id only for those who manage users. */
export interface LoginView {
    provider: string;
    subject: string | null;
    username: string;
    displayName: string;
    linkedMs: number;
    lastUsedMs: number;
}

/** A character of the player's: its tile only for those who read characters, its address for those who see addresses. */
export interface PlayerCharacter {
    realm: string;
    totalLevel: number;
    combatLevel: number;
    questPoints: number;
    online: Online | null;
    lastSeenMs: number;
    lastWorld: number | null;
    x: number | null;
    y: number | null;
    lastIp: string | null;
}

export interface Former {
    name: string;
    changedMs: number;
    changedBy: string;
    reason: string;
}

export interface PlayerAccount {
    name: string;
    createdMs: number;
    creationIp: string | null;
    formerNames: Former[];
    characters: PlayerCharacter[];
}

export interface Player {
    handle: string;
    label: string;
    rank: number;
    groupName: string;
    /** -1 for good, 0 for none, else until when (ms). */
    bannedUntil: number;
    muteExpires: number;
    globalMute: number;
    createdMs: number;
    onlineLimit: {online: Record<string, number>; limit: number; override: number | null};
    logins: LoginView[];
    accounts: PlayerAccount[];
    /** A test login: no sign-in method, used by View as alone. */
    test: boolean;
}

/**
 * A `staff_actions` row, its detail as the reader may see it; its user and its issuer's user by their handles; who did
 * it, its action's label and what it did on one line as the server words them (AuditLines).
 */
export interface StaffRow {
    atMs: number;
    world: number;
    account: string | null;
    issuer: string | null;
    by: string;
    action: string;
    label: string;
    line: string;
    detail: Record<string, unknown> | null;
    user: string | null;
    issuerUser: string | null;
}

export interface ActionPage {
    actions: StaffRow[];
    cursor: string | null;
}

/** A game session of the login history; its address and port only for those who see addresses. */
export interface GameSession {
    world: number;
    realm: string | null;
    account: string | null;
    username: string;
    loginAt: number;
    logoutAt: number | null;
    end: string | null;
    endEstimated: boolean;
    ip?: string | null;
    client: {family: string | null; version: number; webSocket: boolean};
}

export interface SessionPage {
    sessions: GameSession[];
    cursor: string | null;
}

function query(path: string, params: Record<string, string | number | readonly string[] | null | undefined>): string {
    const p = new URLSearchParams();
    for (const [k, v] of Object.entries(params)) {
        if (Array.isArray(v)) for (const each of v as readonly string[]) p.append(k, each);
        else if (v != null && v !== "") p.set(k, String(v));
    }
    const s = p.toString();
    return s ? `${path}?${s}` : path;
}

/** A player by an account's name or by the user's handle. */
export const fetchPlayer = (by: {account: string} | {user: string}) =>
    json<Player>(query("/api/staff/players", "account" in by ? {account: by.account} : {user: by.user}));

/** The user's rank set (`manage_ranks`): to a group below the viewer's own, for a user below it. */
export const setRank = (user: string, rank: number) =>
    json<{user: string; rank: number; groupName: string; before: number}>(`/api/staff/users/${user}/rank`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({rank}),
    });

/** The user banned for `minutes` (-1 for good) or their ban lifted (0) (`ban`); their characters online kicked. */
export const ban = (user: string, minutes: number, reason: string) =>
    json<{user: string; bannedUntil: number; online: number}>(`/api/staff/users/${user}/ban`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({minutes, reason}),
    });

/**
 * The user muted for `minutes` (-1 for good) or their mute lifted (0) (`mute`): global chat alone with `global`, untold
 * with `shadow`; a longer mute in force refused (409 `in_force`) unless `force`.
 */
export const mute = (user: string, minutes: number, global: boolean, shadow: boolean, reason: string, force: boolean) =>
    json<{user: string; online: number}>(`/api/staff/users/${user}/mute`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({minutes, global, shadow, reason, force}),
    });

/**
 * A ban or mute of the users related by address: their handles and labels, those passed over and why, and upstream's
 * line to the staff member. `users` null previews it, nothing changed; else it is the handles the preview answered,
 * which alone it may change.
 */
export interface Related {
    user: string;
    users: string[];
    affected: string[];
    skipped: string[];
    staff: string[];
    longer: string[];
    gone: string[];
    unpreviewed: string[];
    message: string;
}

/** Every user related to the user by address banned for `minutes` (-1 for good) or their bans lifted (0) (`ban_related`). */
export const banRelated = (user: string, minutes: number, reason: string, users: string[] | null) =>
    json<Related>(`/api/staff/users/${user}/ban-related`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify(users == null ? {minutes, reason, preview: true} : {minutes, reason, users}),
    });

/** Every user related to the user by address muted for `minutes` (-1 for good) or their mutes lifted (0) (`mute`). */
export const muteRelated = (
    user: string,
    minutes: number,
    shadow: boolean,
    reason: string,
    force: boolean,
    users: string[] | null,
) =>
    json<Related>(`/api/staff/users/${user}/mute-related`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify(
            users == null ? {minutes, shadow, reason, force, preview: true} : {minutes, shadow, reason, force, users},
        ),
    });

/** A host held, null to those who do not see addresses: -1 for good, else its end (ms). */
export interface IpHeld {
    host: string | null;
    until: number;
}

/** The IP bans and IP mutes held (`ip_sanctions`). */
export const fetchIps = () => json<{bans: IpHeld[]; mutes: IpHeld[]}>("/api/staff/ips");

/**
 * `target`, an IP address or an account's name, IP banned or muted for `minutes` (-1 for good) or lifted (0)
 * (`ip_sanctions`); upstream's line to the staff member. `host` is null where an account's address was found for staff
 * who do not see addresses.
 */
export const setIp = (kind: "ban" | "mute", target: string, minutes: number, reason: string) =>
    json<{host: string | null; until: number; account: string | null; message: string}>(`/api/staff/ips/${kind}`, {
        method: "PUT",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({target, minutes, reason}),
    });

/** A View as session of the user (`view_as`), for a tab of its own; the token is in this answer alone. */
export const viewAs = (user: string) =>
    json<{token: string; until: number}>(`/api/staff/users/${user}/view-as`, {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: "{}",
    });

/** A test login named `name` (`users`): its handle. */
export const newLogin = (name: string) =>
    json<{user: string}>("/api/staff/users", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({name}),
    });

/** A test login deleted (`users`); refused while it owns a character. */
export const deleteLogin = (user: string) =>
    json<{user: string; deleted: boolean}>(`/api/staff/users/${user}`, {
        method: "DELETE",
        headers: {"Content-Type": "application/json"},
        body: "{}",
    });

/** Every character of the user's online kicked (`kick`). */
export const kick = (user: string) =>
    json<{user: string; online: number}>(`/api/staff/users/${user}/kick`, {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: "{}",
    });

export const fetchActivity = (user: string, sort: Sort<ActionSort>, cursor: string | null) =>
    json<ActionPage>(query("/api/staff/players/activity", {user, ...sortParams(sort), cursor}));

export const fetchSessions = (user: string, sort: Sort<SessionSort>, cursor: string | null) =>
    json<SessionPage>(query("/api/staff/players/sessions", {user, ...sortParams(sort), cursor}));

/** The audit's filters, as the page's address and the route take them. */
export interface AuditFilter {
    issuer: string;
    account: string;
    /** A row of any of them; when none, every action but the routine ones, unless `routine`. */
    actions: readonly string[];
    /** Views and website sessions too, where no action is checked. */
    routine: boolean;
    /** `YYYY-MM-DD`, UTC days, `to` included. */
    from: string;
    to: string;
}

export const fetchActions = (f: {
    issuer: string;
    account: string;
    actions: readonly string[];
    routine: boolean;
    fromMs: number | null;
    toMs: number | null;
    sort: Sort<ActionSort>;
    cursor: string | null;
}) =>
    json<ActionPage>(
        query("/api/staff/actions", {
            issuer: f.issuer,
            account: f.account,
            action: f.actions,
            routine: f.routine && f.actions.length === 0 ? "true" : null,
            from: f.fromMs,
            to: f.toMs,
            ...sortParams(f.sort),
            cursor: f.cursor,
        }),
    );

/** An action the audit holds: its label, and whether the audit leaves it out until asked (views, website sessions). */
export interface ActionKind {
    action: string;
    label: string;
    routine: boolean;
}

/** The actions the audit holds, each once, by label: what its action filter offers. */
export const fetchActionKinds = () => json<{actions: ActionKind[]}>("/api/staff/actions/kinds").then((r) => r.actions);

/** A character of a realm's list: its user by handle and label; its last address only for those who see addresses. */
export interface ListedCharacter {
    account: string;
    user: string;
    label: string;
    rank: number;
    groupName: string;
    combatLevel: number;
    createdMs: number;
    /** 0 for never. */
    lastLoginMs: number;
    online: Online | null;
    /** The world of its last session; null for none. */
    lastWorld: number | null;
    lastIp: string | null;
    /** The former name `q` matched, where the account's name does not start with it. */
    formerName: string | null;
}

/**
 * Every character of `realm`, in `sort`'s order; where `q` is given, those of the accounts whose name or a former name
 * starts with it, or (for those who see addresses) an address the account was made from or last logged in from; where
 * `online`, those online now alone.
 */
export const fetchCharacters = (f: {
    realm: string;
    q: string;
    online: boolean;
    sort: Sort<CharacterSort>;
    cursor: string | null;
}) =>
    json<{characters: ListedCharacter[]; cursor: string | null}>(
        query("/api/staff/characters", {
            realm: f.realm,
            q: f.q,
            online: f.online ? "true" : null,
            ...sortParams(f.sort),
            cursor: f.cursor,
        }),
    );

/** A user's provider login, its user by handle and label; no subject. */
export interface ListedLogin {
    provider: string;
    username: string;
    displayName: string;
    user: string;
    label: string;
    linkedMs: number;
    /** 0 until its first sign-in. */
    lastUsedMs: number;
    /** A test login's row: no provider or names, made at `linkedMs`. */
    test: boolean;
}

/** Every user's provider logins in `sort`'s order, those whose username, display name or user's label starts with `q`. */
export const fetchLogins = (f: {q: string; sort: Sort<LoginSort>; cursor: string | null}) =>
    json<{logins: ListedLogin[]; cursor: string | null}>(
        query("/api/staff/logins", {q: f.q, ...sortParams(f.sort), cursor: f.cursor}),
    );

/** A container's stack as the last save stored it; `worn` where the inventory says. */
export interface StoredSlot {
    item: number;
    amount: number;
    noted: boolean | null;
    worn: boolean | null;
}

export interface StoredEquipped {
    slot: number;
    item: number;
    amount: number;
    noted: boolean;
}

/** Who a character is: its addresses only for those who see addresses. */
export interface CharacterIdentity {
    account: string;
    realm: string;
    user: string | null;
    label: string | null;
    rank: number;
    groupName: string;
    /** 0 none, 1 Ironman, 2 Ultimate, 3 Hardcore; null where the world keeps no iron man row. */
    ironMode: number | null;
    ironRestriction: number | null;
    ironHcDeath: number | null;
    createdMs: number;
    lastLoginMs: number;
    /** 0 for none recorded. */
    lastLogoutMs: number;
    online: Online | null;
    lastWorld: number | null;
    combatLevel: number;
    totalLevel: number;
    creationIp: string | null;
    lastIp: string | null;
}

/** What the character's last save stored. */
export interface CharacterState {
    x: number;
    y: number;
    fatigue: number;
    questPoints: number;
    combatStyle: number;
    inventory: StoredSlot[];
    equipment: StoredEquipped[];
    bank: StoredSlot[];
    presets: {preset: number; inventory: StoredSlot[]; equipment: StoredEquipped[]}[];
    /** Each skill's levels and its whole experience. */
    skills: {current: number; max: number; experience: number}[];
    quests: {id: number; stage: number}[];
    kills: {npc: number; count: number}[];
    pkKills: number;
    pkDeaths: number;
    npcKills: number;
    cache: {key: string; type: "int" | "string" | "boolean" | "long"; value: string}[];
    privacy: {blockChat: number; blockPrivate: number; blockTrade: number; blockDuel: number};
    /** 0 never saved. */
    savedAtMs: number;
}

export interface CharacterPage {
    identity: CharacterIdentity;
    /** Null below the character capability. */
    state: CharacterState | null;
    /** The look its last save shows, as the world feed's appearance token; null without the state or the realm's game data. */
    look: string | null;
    /** Whether the realm's worn items go to an equipment tab; null without the state or the realm's game data. */
    equipmentTab: boolean | null;
    questList?: {quest: number; name: string; members: boolean; questPoints: number}[];
}

/** An item passed between characters: whether this one gave it, the other by its account's name. */
export interface Handover {
    atMs: number;
    world: number;
    gave: boolean;
    other: string | null;
    item: number;
    noted: boolean;
    amount: number;
    cause: string;
}

/** A game log line the character is party to; a trade's items each way. */
export interface CharacterLogLine {
    atMs: number;
    world: number;
    kind: "chat" | "private" | "global" | "trade" | "generic" | "drop" | "live_feed";
    actor: string | null;
    target: string | null;
    message: string | null;
    detail: Record<string, unknown> | null;
    actorItems: {item: number; amount: number}[] | null;
    targetItems: {item: number; amount: number}[] | null;
}

/** What the character's world shows of it now, while it is online; a list null until its world has sent it. */
export interface CharacterLive {
    world: number;
    x: number;
    y: number;
    floor: number;
    hp: number;
    maxHp: number;
    combat: number;
    inCombat: boolean;
    inventory: {item: number; amount: number; noted: boolean; worn: boolean}[] | null;
    bank: {item: number; amount: number; noted: boolean; worn: boolean}[] | null;
    skills: CharacterState["skills"] | null;
    quests: CharacterState["quests"] | null;
    cache: CharacterState["cache"] | null;
    fatigue: number | null;
    equipment: StoredEquipped[] | null;
}

const characterPath = (realm: string, name: string) =>
    `/api/staff/characters/${encodeURIComponent(realm)}/${encodeURIComponent(name)}`;

export const fetchCharacterPage = (realm: string, name: string) => json<CharacterPage>(characterPath(realm, name));

export const fetchCharacterStaff = (realm: string, name: string, sort: Sort<ActionSort>, cursor: string | null) =>
    json<ActionPage>(query(`${characterPath(realm, name)}/staff`, {...sortParams(sort), cursor}));

export const fetchCharacterSessions = (realm: string, name: string, sort: Sort<SessionSort>, cursor: string | null) =>
    json<SessionPage>(query(`${characterPath(realm, name)}/sessions`, {...sortParams(sort), cursor}));

export const fetchHandovers = (realm: string, name: string, sort: Sort<HandoverSort>, cursor: string | null) =>
    json<{handovers: Handover[]; cursor: string | null}>(
        query(`${characterPath(realm, name)}/handovers`, {...sortParams(sort), cursor}),
    );

export const fetchCharacterLog = (realm: string, name: string, kinds: string, cursor: string | null) =>
    json<{lines: CharacterLogLine[]; cursor: string | null}>(
        query(`${characterPath(realm, name)}/log`, {kinds, cursor}),
    );

/** The live stream's address: server-sent `live`, `unseen`, `gone` and `offline` events. */

/** Where an item edit takes from or puts to. */
export type Box = "inventory" | "bank" | "equipment";

/**
 * A staff edit of a character (docs/staff-edits.md): an item op names the slot, the item and the amount the page saw
 * there, so an edit of a slot that has moved since is refused.
 */
export type StaffEdit =
    | {kind: "remove"; from: Box; slot: number; item: number; noted: boolean; expected: number; amount: number}
    | {kind: "spawn"; to: "inventory" | "bank"; item: number; noted: boolean; amount: number}
    | {
          kind: "move";
          from: "inventory" | "bank";
          slot: number;
          item: number;
          noted: boolean;
          expected: number;
          amount: number;
          to: "inventory" | "bank";
      }
    | {kind: "drop"; slot: number; item: number; noted: boolean; expected: number; amount: number}
    | {kind: "stat"; skill: number; current: number; max: number}
    /** `xp` whole experience; the levels move with it. */
    | {kind: "xp"; skill: number; xp: number}
    | {kind: "location"; x: number; y: number}
    | {kind: "quest"; quest: number; stage: number}
    | {kind: "cache"; key: string; type: "int" | "string" | "boolean" | "long" | null; value: string | null}
    | {kind: "fatigue"; percent: number}
    | {kind: "equip"; slot: number; item: number; noted: boolean; expected: number; force: boolean}
    | {kind: "unequip"; from: "inventory" | "equipment"; slot: number; item: number; noted: boolean; expected: number}
    /** Made in order, each on what the ones before it left: all, or none where one is refused (`edit N: why`). */
    | {kind: "batch"; edits: StaffEdit[]};

/**
 * An edit as it stands: pending (202) until the world holding the character makes or refuses it. A batch's before and
 * after are its edits', in order; its line theirs, one a line.
 */
export interface EditOutcome {
    id: string;
    status: "pending" | "applied" | "refused";
    line: string | null;
    op: StaffEdit;
    before: Record<string, unknown> | unknown[] | null;
    after: Record<string, unknown> | unknown[] | null;
    world: number | null;
    issuer: string;
    atMs: number;
}

/** `edit` of the character, by the id the page drew for it: sent again with the same id, the first's outcome. */
export const sendEdit = (realm: string, name: string, id: string, edit: StaffEdit) =>
    json<EditOutcome>(`${characterPath(realm, name)}/edits`, {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({id, edit}),
    });

/** The edit `id` once made or refused, or as it stands after the server's wait. */
export const fetchEdit = (id: string) => json<EditOutcome>(`/api/staff/edits/${encodeURIComponent(id)}`);
