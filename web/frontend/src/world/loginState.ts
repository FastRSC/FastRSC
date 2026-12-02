import {type StaffStatus, statusOf} from "./worldApi.ts";

/**
 * Whether `a` and `b` are the same login: logged out alike (the login checked, or not), or the same account with the same
 * rights and characters.
 */
export function sameLogin(a: StaffStatus, b: StaffStatus): boolean {
    if (!a.authed || !b.authed) return a.authed === b.authed && (a.unchecked === true) === (b.unchecked === true);
    const ac = a.characters ?? [];
    const bc = b.characters ?? [];
    return (
        a.username === b.username &&
        (a.staff !== false) === (b.staff !== false) &&
        ac.length === bc.length &&
        ac.every((c, i) => c === bc[i])
    );
}

/**
 * The page's login once a socket's `session` event, `data`, names the login it is served as: that login, or `prev` itself
 * when it is the same one, so nothing that depends on it changes.
 */
export function loginFromSession(prev: StaffStatus, data: unknown): StaffStatus {
    const next = statusOf(data as Parameters<typeof statusOf>[0]);
    return sameLogin(prev, next) ? prev : next;
}
