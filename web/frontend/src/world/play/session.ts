// The page's control of the character it plays (docs/2026-11-24-world-map.md §7.8): asked for on the watched world,
// granted, refused or ended by the world's CONTROLLED, carried across links by the map link's controls (live/mapLink.ts
// MapPlay). A refusal or an end gives the page back to watching, with the words for it.
import {
    ENDED_LEFT_WORLD,
    ENDED_LOGGED_OUT,
    ENDED_SIGNED_OUT,
    REFUSED_IN_TRANSITION,
    type ControlState,
} from "./types.ts";

/** A refusal while the character's session changes hands is asked again after this, ms ... */
const RETRY_MS = 1_000;
/** ... for this long from the first ask, ms; then it stands. */
const RETRY_FOR_MS = 15_000;

/** The session's clock and timer, a test's own in tests. */
export interface Timing {
    now(): number;
    after(ms: number, run: () => void): () => void;
}

const REAL_TIMING: Timing = {
    now: () => performance.now(),
    after: (ms, run) => {
        const t = setTimeout(run, ms);
        return () => clearTimeout(t);
    },
};

/** The map link's controls, as live/mapLink.ts' MapPlay offers them. */
export interface Controls {
    control(world: number, name: string): number;
    state(id: number): ControlState | null;
    release(id: number): void;
    subscribe(listener: (id: number, state: ControlState) => void): () => void;
}

/** The character the page plays, and how its control stands. */
export interface Playing {
    world: number;
    name: string;
    /** The control's page id. */
    id: number;
    state: ControlState;
}

/**
 * The login's answer as the custom client words it, its first line (orsc/mudclient.java:15451-15529 at 273e630b6): a
 * control is refused with the answer the character's login would have had.
 */
export function refusalText(code: number): string {
    switch (code) {
        case 3:
            return "Invalid username or password.";
        case 4:
            return "That username is already logged in.";
        case 5:
            return "The client has been updated.";
        case 6:
            return "You may only use 1 character at once.";
        case 7:
            return "Login attempts exceeded!";
        case 10:
            return "That username is already in use.";
        case 11:
            return "Account temporarily disabled.";
        case 12:
            return "Account permanently disabled.";
        case 14:
            return "Sorry! This world is currently full.";
        case 15:
            return "You need a members account";
        case 24:
            return "This world does not accept new players.";
        case 25:
            return "None of your characters can log in.";
        default:
            return "Error unable to login.";
    }
}

/** An end's words; null for a logout, which the player sees for themselves. */
export function endedText(code: number): string | null {
    switch (code) {
        case ENDED_LOGGED_OUT:
            return null;
        case ENDED_LEFT_WORLD:
            return "Playing on another world";
        case ENDED_SIGNED_OUT:
            return "Signed out";
        default:
            // ENDED_LINK_RULES, and any code the page does not know.
            return "Control ended";
    }
}

/**
 * The control's lifecycle. `changed` hears each change: what is played now (null: watching again) and, where the world
 * refused or ended it, the words for that.
 */
export class PlaySession {
    private now: Playing | null = null;
    private readonly controls: Controls;
    private readonly changed: (playing: Playing | null, words: string | null) => void;
    private readonly unsubscribe: () => void;
    private readonly timing: Timing;
    /** When the character was first asked for, and the pending ask again's cancel. */
    private firstAsk = 0;
    private cancelRetry: (() => void) | null = null;

    constructor(
        controls: Controls,
        changed: (playing: Playing | null, words: string | null) => void,
        timing: Timing = REAL_TIMING,
    ) {
        this.controls = controls;
        this.changed = changed;
        this.timing = timing;
        this.unsubscribe = controls.subscribe((id, state) => this.controlled(id, state));
    }

    /** Stops hearing the controls, letting go of the one played. */
    close(): void {
        this.stop();
        this.unsubscribe();
    }

    get playing(): Playing | null {
        return this.now;
    }

    /** The id a granted control goes under, else null: nothing is sent without it. */
    get grantedId(): number | null {
        const p = this.now;
        return p?.state.state === "granted" ? p.id : null;
    }

    /** Asks for `name` on `world`, letting go of any other. */
    play(world: number, name: string): void {
        this.cancelRetry?.();
        this.cancelRetry = null;
        if (this.now) this.controls.release(this.now.id);
        this.firstAsk = this.timing.now();
        this.ask(world, name);
    }

    /** Watching again, the page's own choice. The world keeps the session by its own rules. */
    stop(): void {
        this.cancelRetry?.();
        this.cancelRetry = null;
        if (!this.now) return;
        this.controls.release(this.now.id);
        this.set(null, null);
    }

    private ask(world: number, name: string): void {
        // The id is known only once control() returns: the state it tells meanwhile is set below.
        this.now = null;
        const id = this.controls.control(world, name);
        this.set({world, name, id, state: this.controls.state(id) ?? {state: "asking"}}, null);
    }

    /** A control's state: a refusal or an end with the world's code is final; "lost" waits for the next link. */
    private controlled(id: number, state: ControlState): void {
        const p = this.now;
        if (p?.id !== id) return;
        if (state.state === "refused") {
            this.controls.release(id);
            // The session is being taken over or is leaving, for a tick or two: asked again a while.
            if (state.code === REFUSED_IN_TRANSITION && this.timing.now() - this.firstAsk < RETRY_FOR_MS) {
                this.set({...p, state: {state: "asking"}}, null);
                this.cancelRetry = this.timing.after(RETRY_MS, () => {
                    this.cancelRetry = null;
                    if (this.now?.id === id) this.ask(p.world, p.name);
                });
                return;
            }
            this.set(null, refusalText(state.code));
        } else if (state.state === "ended" && state.code !== "lost") {
            this.controls.release(id);
            this.set(null, endedText(state.code));
        } else {
            this.set({...p, state}, null);
        }
    }

    private set(p: Playing | null, words: string | null): void {
        this.now = p;
        this.changed(p, words);
    }
}
