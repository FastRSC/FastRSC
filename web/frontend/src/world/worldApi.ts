import type {Held} from "@rsc-map-renderer/livemap";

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
    /** `quest`: a line of a dialogue one of the viewer's own characters' clients show (§7.5). */
    kind: "public" | "private" | "clan" | "global" | "quest";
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
    /** When a View as session ends, epoch ms (`viewAs.ts`); absent for any other. */
    viewAsUntil?: number;
}

/**
 * A login's answer as the service gives it, from `/api/auth/status` or a logout, and as the page's boot block's
 * `session` names the login the page is served as.
 */
export function statusOf(body: {
    authed: boolean;
    username: string | null;
    staff?: boolean;
    characters?: string[];
    unchecked?: boolean;
    viewAsUntil?: number | null;
}): StaffStatus {
    // A service that does not say logs in staff alone.
    return {
        authed: body.authed,
        username: body.username,
        staff: body.authed && body.staff !== false,
        characters: body.characters ?? (body.username ? [body.username] : []),
        ...(!body.authed && body.unchecked === true ? {unchecked: true} : {}),
        ...(body.authed && body.viewAsUntil != null ? {viewAsUntil: body.viewAsUntil} : {}),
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

/**
 * The `details` event's data: what the player a viewer inspects holds, under the key the viewer holds it by. `none`:
 * the viewer may not see this player's holdings, or the world's feed sends none.
 */
export interface Holdings extends Held {
    world: number;
    key: number;
}
