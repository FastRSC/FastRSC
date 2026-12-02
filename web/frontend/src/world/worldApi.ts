import type {Held} from "@livemap";

/** A world of the realm as the map service reads its feed; the public map is not sent the tick or NPC and item counts. */
export interface WorldInfo {
    world: number;
    name: string;
    /** Whether its feed is read and has sent a full snapshot. */
    live: boolean;
    tick?: number;
    /** Staff are sent every player; the public map, the players `::online` counts. */
    players: number;
    npcs?: number;
    ground?: number;
}

/** A line of a world's chat, as its feed sent it. */
export interface WorldChatLine {
    seq: number;
    tick: number;
    /** When the service read it, epoch ms. */
    at: number;
    kind: "public" | "private" | "clan" | "global";
    from: string;
    /** The sender's player index; -1 when unknown. */
    fromIndex: number;
    /** A private line's recipient, a clan line's clan. */
    to: string | null;
    text: string;
    /** Whether it reached none of the viewer's own characters: marked for staff only. */
    distant: boolean;
}

/** The chat-history event's data: the lines of a world heard before its seed; later ones come in its binary frames. */
export interface WorldChatFrame {
    world: number;
    lines: WorldChatLine[];
}

export interface StaffStatus {
    authed: boolean;
    username: string | null;
    /** Whether the session is staff's, who are sent everything; else it is sent its own characters in full. */
    staff?: boolean;
    /** The names of the characters the session owns. */
    characters?: string[];
    /** Logged out only because the service cannot check the login now: it is served the public's view meanwhile. */
    unchecked?: boolean;
}

/**
 * A login's answer as the service gives it, from `/api/auth/status`, a login or a logout, and as the socket's `session`
 * event states the scope the socket is served.
 */
export function statusOf(body: {
    authed: boolean;
    username: string | null;
    staff?: boolean;
    characters?: string[];
    unchecked?: boolean;
}): StaffStatus {
    // A service that does not say logs in staff alone.
    return {
        authed: body.authed,
        username: body.username,
        staff: body.authed && body.staff !== false,
        characters: body.characters ?? (body.username ? [body.username] : []),
        ...(!body.authed && body.unchecked === true ? {unchecked: true} : {}),
    };
}

async function status(r: Response): Promise<StaffStatus> {
    return statusOf((await r.json()) as Parameters<typeof statusOf>[0]);
}

/** Who is logged in; throws when the service gives no answer (it cannot be reached, or cannot tell now: a 5xx). */
export async function fetchStaffStatus(): Promise<StaffStatus> {
    const r = await fetch("/api/auth/status");
    if (!r.ok) throw new Error(`/api/auth/status → ${r.status}`);
    return status(r);
}

/**
 * {@link fetchStaffStatus}, asked again after each of `waits` (ms) while it gives no answer; throws the last failure
 * once they are spent.
 */
export async function fetchStaffStatusRetrying(
    waits: readonly number[],
    sleep: (ms: number) => Promise<void> = (ms) => new Promise((r) => setTimeout(r, ms)),
): Promise<StaffStatus> {
    for (let i = 0; ; i++) {
        try {
            return await fetchStaffStatus();
        } catch (e) {
            if (i >= waits.length) throw e;
            await sleep(waits[i]);
        }
    }
}

/** Logs in; a refusal throws with what to tell the viewer. */
export async function staffLogin(username: string, password: string): Promise<StaffStatus> {
    const r = await fetch("/api/auth/login", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({username, password}),
    });
    if (r.status === 401) throw new Error("that name and password were not accepted");
    if (r.status === 429) throw new Error("too many wrong logins: try again in a few minutes");
    if (r.status === 503) throw new Error("the server cannot check logins right now");
    if (!r.ok) throw new Error(`/api/auth/login → ${r.status}`);
    return status(r);
}

/**
 * For a viewer just logged in: the key staff hold the player by whom the public knows in `world` by `publicId`; null
 * for no such player.
 */
export async function staffPlayerKey(world: number, publicId: number): Promise<number | null> {
    const r = await fetch(`/api/auth/player?${new URLSearchParams({world: String(world), public: String(publicId)})}`);
    if (r.status === 404) return null;
    if (!r.ok) throw new Error(`/api/auth/player → ${r.status}`);
    return ((await r.json()) as {key: number}).key;
}

export async function staffLogout(): Promise<StaffStatus> {
    const r = await fetch("/api/auth/logout", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: "{}",
    });
    if (!r.ok) throw new Error(`/api/auth/logout → ${r.status}`);
    return status(r);
}

/**
 * The `details` event's data: what the player a viewer inspects holds, under the key the viewer holds it by. `none`:
 * the viewer may not see this player's holdings, or the world's feed sends none.
 */
export interface Holdings extends Held {
    world: number;
    key: number;
}
