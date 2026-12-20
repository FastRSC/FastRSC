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
import type {Tile} from "./route.ts";
import type {TickUse} from "./budget.ts";
import type {LogLine} from "./lab.ts";
import type {BotScreens} from "./windows.ts";
import type {TickRecord} from "./ticks.ts";
import type {Logged, Origin} from "./session.ts";
import type {MemoryKind, MemoryPart} from "../lang/machine.ts";

/** The lab bot's character's name: its memory's (`bot.memory`). */
export const LAB_BOT = "Labbot";

/**
 * What the lab does to its bot and the world's NPCs from outside the bot's client, each through the world's lab calls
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
     * seed the worker picks, its bot started as the scriptConfig of `files`' `entry` says, running it; and running on
     * when `run`.
     */
    | {
          k: "open";
          realm: Realm;
          root: string;
          files: Files;
          entry: string;
          seed: string | null;
          run: boolean;
          /** The memory the page keeps for the bot, the realm's world and the user. */
          memory: MemoryPart[];
      }
    /**
     * The files' new texts from the next tick, `entry` the script's path in them now, the variables it still declares
     * kept: an input of the run.
     */
    | {k: "edit"; files: Files; entry: string}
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
     * or with `hint`, a log line's `n`, as its route hint kept it (lab.ts `RouteHint`); with `all`, every route known
     * besides, judged for that state.
     */
    | {k: "route"; id: number; from: Tile; to: Tile; hint: number | null}
    /** What the bot's tick `tick` left, of the run of `seed`, for looking back at it. */
    | {k: "inspect"; seed: string; tick: number}
    /** What a replay of the run needs: its origin and its inputs (`history`). */
    | {k: "history"}
    /**
     * A replay of a run, in a worker of its own: `realm`'s world booted from `origin`'s seed, `log`'s inputs made at
     * their ticks, until the bot's tick `to` is over, or the world's tick `end`, the run's own last, comes; then a run
     * as any other, paused, its inputs still to come made at theirs.
     */
    | {k: "replay"; realm: Realm; root: string; origin: Origin; log: Logged[]; to: number; end: number}
    /** A replay's inputs still to come dropped: it goes on as a run of its own. */
    | {k: "cut"}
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

/** The world and the bot after a tick. */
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
    /** The bot's name, which the camera follows, and its tile. */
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
    evals: {tick: number; why: string | null; out?: true}[];
    /** What the bot's last ticks took of the world's bucket (budget.ts), the latest last. */
    uses: TickUse[];
    /** The script's latest run, and the text of the entry it ran. */
    run: TickResult | null;
    runSource: string | null;
    /** The script's variables, by file and name, each as a template string shows it. */
    state: Record<string, string>;
    stopped: string | null;
    /** Not stopped, or stopped and runs on with Run or Step: its bot is still in the world. */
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
    /** A run has started: the quests its world's characters' stages are of, and what of a character its conf has. */
    | {k: "started"; quests: QuestRow[]; traits: Traits}
    /** The script's text does not compile: the bot keeps the one it runs. */
    | {k: "error"; message: string}
    /** Ask `id`'s answer; or why there is none (`failed`). */
    | {k: "routed"; id: number; answer: RoutesAnswer | null; failed: string | null}
    /** The run's origin and its inputs so far, the world's ticks so far (`end`). */
    | {k: "history"; origin: Origin; log: Logged[]; end: number}
    /**
     * A replay catching up: the bot's tick it is at, and `to`, the one it goes to; the ms its world took to boot, and
     * those its ticks have taken.
     */
    | {k: "replaying"; tick: number; to: number; bootMs: number; ms: number; ticks: number}
    /** Tick `tick` of the run of `seed` as it was left; null when it is not kept, or the run is another. */
    | {k: "inspected"; seed: string; tick: number; record: TickRecord | null};
