import type {AuditFilter, StaffRow} from "./api";

/** Keys of a staff row's detail its line leaves out: the session's id and the address, which every staff read has. */
const QUIET = new Set(["session", "peer", "op", "args"]);

function value(v: unknown): string {
    if (v == null) return "—";
    if (typeof v === "string") return v;
    if (typeof v === "number" || typeof v === "boolean") return String(v);
    return JSON.stringify(v);
}

/**
 * A staff row's detail on one line: a staff read's operation and its arguments, then the rest, `key value` each, the
 * session and the address left out.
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

export const NO_FILTER: AuditFilter = {issuer: "", account: "", action: "", from: "", to: ""};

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
        action: q.get("action") ?? "",
        from: day("from"),
        to: day("to"),
    };
}

/** The audit page's address for `f`, the empty filters left out. */
export function auditHref(f: AuditFilter): string {
    const q = new URLSearchParams();
    for (const k of ["issuer", "account", "action", "from", "to"] as const) {
        const v = f[k].trim();
        if (v !== "") q.set(k, v);
    }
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

/** The characters page's address: the realm, and the start of an account's name where one is given. */
export function charactersHref(realm: string, q: string): string {
    const p = new URLSearchParams({realm});
    if (q.trim() !== "") p.set("q", q.trim());
    return `/staff/characters?${p.toString()}`;
}

/** The logins page's address, with the start of a login's name where one is given. */
export function loginsHref(q: string): string {
    return q.trim() === "" ? "/staff/logins" : `/staff/logins?${new URLSearchParams({q: q.trim()}).toString()}`;
}

/** A player's page, by an account's name or the user's handle, showing `realm`'s characters where one is named. */
export function playerHref(by: {account: string} | {user: string}, realm: string | null): string {
    const base = "account" in by ? `/staff/p/${encodeURIComponent(by.account)}` : `/staff/u/${by.user}`;
    return realm == null ? base : `${base}?${new URLSearchParams({realm}).toString()}`;
}
