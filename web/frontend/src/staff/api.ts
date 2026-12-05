import {json} from "../home/api";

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
    onlineLimit: {online: number; limit: number; override: number | null};
    logins: LoginView[];
    accounts: PlayerAccount[];
}

/** A `staff_actions` row, its detail as the reader may see it; its user and its issuer's user by their handles. */
export interface StaffRow {
    atMs: number;
    world: number;
    account: string | null;
    issuer: string | null;
    action: string;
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

function query(path: string, params: Record<string, string | number | null | undefined>): string {
    const p = new URLSearchParams();
    for (const [k, v] of Object.entries(params)) {
        if (v != null && v !== "") p.set(k, String(v));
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

/** Every character of the user's online kicked (`kick`). */
export const kick = (user: string) =>
    json<{user: string; online: number}>(`/api/staff/users/${user}/kick`, {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: "{}",
    });

export const fetchActivity = (user: string, cursor: string | null) =>
    json<ActionPage>(query("/api/staff/players/activity", {user, cursor}));

export const fetchSessions = (user: string, cursor: string | null) =>
    json<SessionPage>(query("/api/staff/players/sessions", {user, cursor}));

/** The audit's filters, as the page's address and the route take them. */
export interface AuditFilter {
    issuer: string;
    account: string;
    action: string;
    /** `YYYY-MM-DD`, UTC days, `to` included. */
    from: string;
    to: string;
}

export const fetchActions = (f: {
    issuer: string;
    account: string;
    action: string;
    fromMs: number | null;
    toMs: number | null;
    cursor: string | null;
}) =>
    json<ActionPage>(
        query("/api/staff/actions", {
            issuer: f.issuer,
            account: f.account,
            action: f.action,
            from: f.fromMs,
            to: f.toMs,
            cursor: f.cursor,
        }),
    );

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
    lastIp: string | null;
    /** The former name `q` matched, where the account's name does not start with it. */
    formerName: string | null;
}

/**
 * Every character of `realm`, newest made first; where `q` is given, those of the accounts whose name or a former name
 * starts with it, or (for those who see addresses) an address the account was made from or last logged in from.
 */
export const fetchCharacters = (f: {realm: string; q: string; cursor: string | null}) =>
    json<{characters: ListedCharacter[]; cursor: string | null}>(
        query("/api/staff/characters", {realm: f.realm, q: f.q, cursor: f.cursor}),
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
}

/** Every user's provider logins, newest linked first, those whose username, display name or user's label starts with `q`. */
export const fetchLogins = (f: {q: string; cursor: string | null}) =>
    json<{logins: ListedLogin[]; cursor: string | null}>(query("/api/staff/logins", {q: f.q, cursor: f.cursor}));
