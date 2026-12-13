// What the lab's page and its worker (worker.ts) say to each other. The worker holds the world and its bots; the page
// draws what each tick's snapshot says.
import type {WorldEntities} from "@world3d/api";
import type {Traits} from "../../../character/Panels.tsx";
import type {QuestRow} from "../../../character/Progress.tsx";
import type {CharacterLive, StaffEdit} from "../../../staff/api.ts";
import type {Realm} from "../lang/api.ts";
import type {State, TickResult} from "../lang/run.ts";
import type {LogLine} from "./lab.ts";

/** What the lab does to its bot from outside its client, each through the world's lab calls (session.ts). */
export type Poke = {k: "attack"} | {k: "teleport"} | {k: "die"} | {k: "coins"; amount: number};

export type ToWorker =
    /** Fetches the world of `realm`, whose bake is at `root`, its module and its bundle, unless it has. */
    | {k: "boot"; realm: Realm; root: string}
    /**
     * A new run (session.ts) of `realm`'s world, booted first if it is not: a world of its own from `seed`, else from a
     * seed the worker picks, its bot started as `source`'s scriptConfig says, running it.
     */
    | {k: "open"; realm: Realm; root: string; source: string; seed: string | null}
    /** The bot's script from the next tick, the variables it still declares kept: an input of the run. */
    | {k: "edit"; source: string}
    | {k: "run"; on: boolean}
    | {k: "speed"; times: number}
    | {k: "step"}
    | {k: "poke"; poke: Poke}
    /** An edit of the bot's character, the `n`th the page made, as the world makes a staff edit: an input of the run. */
    | {k: "character"; n: number; edit: StaffEdit};

/**
 * The bot's character as its world holds it: what the staff character page shows of one online, `y` with its floor's
 * 944s, its questPoints besides.
 */
export interface LabCharacter {
    x: number;
    y: number;
    fatigue: number;
    hp: number;
    maxHp: number;
    combat: number;
    questPoints: number;
    inventory: NonNullable<CharacterLive["inventory"]>;
    bank: NonNullable<CharacterLive["bank"]>;
    equipment: NonNullable<CharacterLive["equipment"]>;
    skills: NonNullable<CharacterLive["skills"]>;
    quests: NonNullable<CharacterLive["quests"]>;
    cache: NonNullable<CharacterLive["cache"]>;
}

/** What the world made of the page's `n`th edit of the character: its line, or why it refused it. */
export interface Answer {
    n: number;
    line: string | null;
    refused: string | null;
}

export interface Slot {
    id: number;
    amount: number;
    wielded: boolean;
}

/** An item in an equipment tab's slot. */
export interface WornSlot {
    slot: number;
    id: number;
    amount: number;
}

/** What a bot holds as its client shows it. */
export interface Held {
    inventory: Slot[];
    /** The equipment tab's items, on a world with one; null on one without, whose inventory keeps them. */
    equipment: WornSlot[] | null;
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
    held: Held;
    /** The bot's character as its world holds it; null while it is in none. */
    character: LabCharacter | null;
    /** What the world made of the edits of the character since the last snapshot. */
    answers: Answer[];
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
    /** A run has started: the quests its world's characters' stages are of, and what of a character its conf has. */
    | {k: "started"; quests: QuestRow[]; traits: Traits}
    /** The script's text does not compile: the bot keeps the one it runs. */
    | {k: "error"; message: string};
