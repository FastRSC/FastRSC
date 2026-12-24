// What the lab's page and its worker (worker.ts) say to each other. The worker holds the world and its bots; the page
// draws what each tick's snapshot says.
import type {WorldEntities} from "@rsc-map-renderer/world3d/api.ts";
import type {Traits} from "../../../character/traits.ts";
import type {QuestRow} from "../../../character/Progress.tsx";
import type {CharacterLive, StaffEdit} from "../../../staff/api.ts";
import type {Realm} from "../lang/api.ts";
import type {Files} from "../lang/modules.ts";
import type {TickResult} from "../lang/value.ts";
import type {RoutesAnswer} from "../../planner/routes.ts";
import type {Tile} from "../../planner/walker.ts";
import type {TickUse} from "./cpu.ts";
import type {NoteEntry, NoteStatus, Templates} from "../../../home/bots/notes.ts";
import type {LogLine} from "./lab.ts";
import type {BotScreens} from "./drawn.ts";
import type {TickRecord} from "./ticks.ts";
import type {Eval, TickWake, WakeSlot} from "./wake.ts";
import type {BotSpec} from "./session.ts";
import type {MemoryKind, MemoryPart} from "./engine.ts";

/** The first bot's character's name, where the page has named none: its memory's (`bot.memory`). */
export const LAB_BOT = "Labbot";

/**
 * What the lab does to a bot and the world's NPCs from outside the bot's client, each through the world's lab calls
 * (session.ts): a mugger set on the bot, the bot killed, the NPC at `index` killed, or respawned now, or NPC `id`
 * spawned at a tile once.
 */
export type Poke =
    | {k: "attack"}
    | {k: "die"}
    | {k: "killNpc"; index: number}
    | {k: "respawn"; index: number}
    | {k: "spawnNpc"; id: number; x: number; y: number};

/** An NPC waiting to respawn: its index, its type, its spawn's tile (`y` with its floor's 944s), its ticks to go. */
/** A player's look by server index: the renderer's appearance token and worn-items token (null for nothing worn). */
export type Looks = ReadonlyMap<number, {appearance: string; worn: string | null}>;

export interface Respawning {
    index: number;
    id: number;
    x: number;
    y: number;
    ticks: number;
}

export type ToWorker =
    /** Fetches the world of `realm`, whose bake is at `root`, its module and its bundle, unless it has. */
    | {k: "boot"; realm: Realm; root: string}
    /**
     * A new run (session.ts) of `realm`'s world, booted first if it is not: a world of its own from `seed`, else from a
     * seed the worker picks, its `bots` each started as the scriptConfig of its script among `files` says, the first
     * shown; and running on when `run`.
     */
    | {
          k: "open";
          realm: Realm;
          root: string;
          files: Files;
          bots: BotSpec[];
          seed: string | null;
          run: boolean;
          /** The memory the page keeps for the bots, the realm's world and the user. */
          memory: MemoryPart[];
      }
    /** The files' new texts from the next tick, each bot's script's variables it still declares kept: an input. */
    | {k: "edit"; files: Files}
    /** A bot joins the run, or one leaves it: inputs of the run. */
    | {k: "add"; bot: BotSpec}
    | {k: "remove"; name: string}
    /** The bot the snapshots show, and the pokes, edits and resumes are of. */
    | {k: "select"; name: string}
    | {k: "run"; on: boolean}
    | {k: "speed"; times: number}
    /** The page has drawn the latest snapshot: the worker posts the next only after this. */
    | {k: "drawn"}
    | {k: "step"}
    | {k: "poke"; poke: Poke}
    /** An edit of the bot's character, the `n`th the page made, as the world makes a staff edit: an input of the run. */
    | {k: "character"; n: number; edit: StaffEdit}
    /**
     * The route the bot would get from `from` to `to`, for the Route panel (lab/planner): ask `id`. For its state now,
     * or with `hint`, a route hint's number (`LogLine.hint`), for the state the engine kept with it (`Engine.hint`);
     * every route known besides, judged for that state.
     */
    | {k: "route"; id: number; from: Tile; to: Tile; hint: number | null}
    /** What the bot's tick `tick` left, of the run of `seed`, for looking back at it. */
    | {k: "inspect"; seed: string; tick: number}
    /** A part of memory emptied: an input of the run. */
    | {k: "forget"; kind: MemoryKind};

/** Memory as the inspectors show it: each part's entries, each key and its value. */
export type MemoryShown = Record<MemoryKind, [string, string][]>;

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

/** A bot of the run as the fleet's list shows it. */
export interface FleetBot {
    name: string;
    entry: string;
    /** Why its script stopped; null while it runs. */
    stopped: string | null;
    inWorld: boolean;
}

/** The world and the bot shown after a tick. */
export interface Snapshot {
    k: "tick";
    /** The realm of the run's world. */
    realm: Realm;
    tick: number;
    /** The run's seed, which with its inputs repeats it. */
    seed: string;
    /** What the bot's client holds, as the map draws a character's own view. */
    world: WorldEntities;
    /** The world's NPCs waiting to respawn. */
    respawns: Respawning[];
    /** The run's bots, in their order. */
    fleet: FleetBot[];
    /** The bot shown's name, which the camera follows, and its tile. */
    name: string;
    at: {x: number; y: number} | null;
    hits: {current: number; max: number} | null;
    held: Held;
    /** The game windows the bot's client has open; null while none is. */
    screens: BotScreens | null;
    /** The bot's character as its world holds it; null while it is in none. */
    character: LabCharacter | null;
    /** What the world made of the edits of the character since the last snapshot. */
    answers: Answer[];
    log: LogLine[];
    evals: Eval[];
    /** What woke the script in the bot's latest tick (wake.ts); null for none. */
    wake: (TickWake & {tick: number}) | null;
    /** The wake strip's badges for the program running, in the order they came. */
    slots: readonly WakeSlot[];
    /** What the bot's last ticks took of its bucket (cpu.ts), the latest last. */
    uses: TickUse[];
    /** The script's latest run, and the text of the entry it ran. */
    run: TickResult | null;
    runSource: string | null;
    /** The script's variables, by file and name, each as a template string shows it. */
    state: Record<string, string>;
    /** What the script told its owner: its status, its log (`bot.log`), its program's templates. */
    status: NoteStatus | null;
    notes: NoteEntry[];
    templates: Templates | null;
    stopped: string | null;
    /** "Logged out" while its bot is, its script kept until Run or Step logs it in again; null for none. */
    parked: string | null;
    /** Not stopped, or stopped and runs on with Run or Step: its bot is still in the world, or parked. */
    resumable: boolean;
    running: boolean;
    /** The memory changed since the last snapshot, for the page to keep, and all of it as shown; null for no change. */
    memory: {saved: MemoryPart[]; shown: MemoryShown} | null;
}

export type FromWorker =
    | Snapshot
    /**
     * The worker listens: a message posted before it does is lost, its modules' loading (the compiler's) taking
     * a while, so the page posts nothing before this.
     */
    | {k: "listening"}
    | {k: "booted"; ms: number}
    /** The build has no engine to run bots on (engine.ts `engineModule`): the world is not booted. */
    | {k: "nobots"}
    /** A run has started: the quests its world's characters' stages are of, and what of a character its conf has. */
    | {k: "started"; quests: QuestRow[]; traits: Traits}
    /** The script's text does not compile: the bot keeps the one it runs. */
    | {k: "error"; message: string}
    /** Ask `id`'s answer; or why there is none (`failed`). */
    | {k: "routed"; id: number; answer: RoutesAnswer | null; failed: string | null}
    /** Tick `tick` of the run of `seed` as it was left; null when it is not kept, or the run is another. */
    | {k: "inspected"; seed: string; tick: number; record: TickRecord | null};
