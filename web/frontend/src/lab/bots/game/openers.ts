// The world's shops and banks as its content opens them, for the menu scan that bakes their answers
// (gamedata/openerScan.ts) and the tests that open each of them (openers.test.ts): a run of one bot beside each keeper
// and banker, as many as the world has, and what the world's content says opens what (Sandbox.labOpeners).
import type {Realm} from "../lang/api.ts";
import {compileModules} from "../lang/modules.ts";
import type {Openers, PlacedNpc} from "./lab.ts";
import {nodeWorldSource} from "./nodeWorld.ts";
import {type LabBot, LabSession} from "./session.ts";

/** A script that stands still: the probe the world's openers are read for. */
const STILL = `export function onTick(): Action {
    return idle();
}
export const scriptConfig = {lab: {start: {x: 122, y: 520}}};
`;

/** The world's openers on `realm`, as its content says to a new character with no quest started. */
export async function worldOpeners(realm: Realm): Promise<Openers> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["probe.ts", STILL]]),
        bots: [{name: "Probe", entry: "probe.ts"}],
    });
    try {
        return await s.world.openers("Probe");
    } finally {
        s.close();
    }
}

/** A bot of a run of many: its script, by itself, and its name. */
export interface Case {
    name: string;
    src: string;
}

/** The bot's name for the `k`th case: "Case" and its number. */
export const caseName = (k: number) => `Case${String(k)}`;

/**
 * A run on `realm` of the `cases`' bots, each its own script, stepped until each's `finished` variable is "yes" or `ticks`
 * ticks have passed: the bots by case.
 */
export async function runCases(realm: Realm, cases: readonly Case[], ticks: number): Promise<LabBot[]> {
    const files = new Map(cases.map((c) => [`${c.name}.ts`, c.src]));
    for (const c of cases) {
        const r = compileModules(new Map([[`${c.name}.ts`, c.src]]), `${c.name}.ts`);
        if (!r.ok) throw new Error(`${c.name}: ${r.errors.map((e) => e.message).join("; ")}\n${c.src}`);
    }
    const s = await LabSession.start(
        nodeWorldSource(realm),
        {seed: "1", files, bots: cases.map((c) => ({name: c.name, entry: `${c.name}.ts`}))},
        false,
        null,
        cases.length,
    );
    try {
        const bots = cases.map((c) => s.bot(c.name) ?? fail(`no bot ${c.name}`));
        for (let t = 0; t < ticks && bots.some((b) => variable(b, "finished") !== "yes"); t++) await s.step();
        return bots;
    } finally {
        s.close();
    }
}

/** A top-level variable of the bot's script, as its state shows it. */
export const variable = (b: LabBot, name: string) => b.state[`${b.entry}#${name}`] as string | undefined;

function fail(why: string): never {
    throw new Error(why);
}

/** The tile a case's bot starts on: the NPC's spawn. */
export const startOf = (n: PlacedNpc) => `{x: ${String(n.sx)}, y: ${String(n.sy)}}`;

/**
 * A case's levels, in its lab start: every combat skill at 99, so that no aggressive NPC beside a keeper (the bandits by
 * Fat Tony) attacks the bot and ends its conversation.
 */
export const STRONG = "stats: {Attack: 99, Defense: 99, Strength: 99, Hits: 99, Ranged: 99, Prayer: 99, Magic: 99}";

/** The separator of the texts a scan's variables join. */
export const SEP = "\u001f";
