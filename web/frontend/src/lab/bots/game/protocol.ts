// What the lab's page and its worker (worker.ts) say to each other. The worker holds the world and its bots; the page
// draws what each tick's snapshot says.
import type {WorldEntities} from "@world3d/api";
import type {State, TickResult} from "../lang/run.ts";
import type {LogLine} from "./lab.ts";

/** What the world's staff do to the lab's bot, each through a staff command an admin character of the world sends. */
export type Poke = {k: "attack"} | {k: "teleport"} | {k: "die"} | {k: "coins"; amount: number};

export type ToWorker =
    /** Fetches the world of the realm whose bake is at `root`, its module and its bundle; then each `open` is a run of it. */
    | {k: "boot"; root: string}
    /** A new run (session.ts): a world of its own from `seed`, its bot at `template`'s place running `source`. */
    | {k: "open"; template: string; source: string; seed: string}
    /** The bot's script from the next tick, the variables it still declares kept: an input of the run. */
    | {k: "edit"; source: string}
    | {k: "run"; on: boolean}
    | {k: "speed"; times: number}
    | {k: "step"}
    | {k: "poke"; poke: Poke};

export interface Slot {
    id: number;
    amount: number;
    wielded: boolean;
}

/** The world and the bot after a tick. */
export interface Snapshot {
    k: "tick";
    tick: number;
    /** The run's seed, which with its inputs repeats it. */
    seed: string;
    /** What the bot's client holds, as the map draws a character's own view. */
    world: WorldEntities;
    /** The bot's name, which the camera follows, and its tile. */
    name: string;
    at: {x: number; y: number} | null;
    hits: {current: number; max: number} | null;
    inventory: Slot[];
    log: LogLine[];
    evals: {tick: number; why: string | null}[];
    /** The script's latest run, and the source it ran. */
    run: TickResult | null;
    runSource: string | null;
    state: State;
    stopped: string | null;
    running: boolean;
}

export type FromWorker =
    | Snapshot
    /**
     * The worker listens: a message posted before it does is lost, its modules' loading (the compiler's) taking
     * a while, so the page posts nothing before this.
     */
    | {k: "listening"}
    | {k: "booted"; ms: number}
    /** The script's text does not compile: the bot keeps the one it runs. */
    | {k: "error"; message: string};
