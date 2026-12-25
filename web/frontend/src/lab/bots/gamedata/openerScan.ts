// Writes gamedata/openers.json: for each realm, the menu answers that open each shop keeper's shop and each banker's
// bank, found by talking to every keeper and banker of the world's content (Sandbox.labOpeners) in the lab's real world
// and trying their menus' options, breadth first, until the window opens. Run it again when the content changes (the
// lab's openers test fails, naming the keeper it cannot open), then gamedata/make.ts:
//
//   node web/frontend/src/lab/bots/gamedata/openerScan.ts
//
// Gradle's :web:frontend:worldTest inputs must be built (nodeWorld.ts). A keeper no option opens for a new character is
// tried again with every quest done (and the cache STATES names); one that opens for neither is written with no answers
// and `opens: false`.
import {writeFileSync} from "node:fs";
import {type Case, caseName, runCases, STRONG, startOf, variable, worldOpeners} from "../game/openers.ts";
import type {PlacedNpc} from "../game/lab.ts";
import {REALMS, type Realm} from "../lang/api.ts";

/** The deepest a menu's answers go, and the most paths a bot tries. */
const DEPTH = 3;
const MOST = 30;
/** Ticks with no menu, no window and no line, after the talk or an answer, before a path is taken to lead nowhere. */
const QUIET = 50;
/** A run's ticks at most: every path of every bot. */
const TICKS = 4000;

/** The scan's script for the NPC at `index`, opening a `kind`, its bot started on `start`. */
export function scanScript(
    index: number,
    kind: "shop" | "bank",
    start: string,
    quests: boolean,
    cache: Cache = {},
): string {
    const opened = kind === "shop" ? "bot.shopOpen" : "bot.bankOpen";
    return `const INDEX = ${String(index)};
let queue: number[][] = [[]];
let path: number[] = [];
let step = 0;
let texts: string[] = [];
let quiet = 0;
let clear = false;
let talked = -1;
let heard = false;
let fought = false;
let tried = 0;
let found = "";
let tree = "";
let finished = "no";
let ticks = 0;
function joined(texts: readonly string[]): string {
    let s = "";
    for (const t of texts) s = s === "" ? t : \`\${s}\\n\${t}\`;
    return s;
}
/** The next path, or none left: finished. */
function next(): Action {
    const p = queue.shift();
    if (p === undefined || tried >= ${String(MOST)}) {
        finished = "yes";
        return idle();
    }
    path = p;
    step = 0;
    texts = [];
    quiet = 0;
    clear = false;
    talked = -1;
    heard = false;
    tried++;
    return idle();
}
function talk(): Action {
    const n = bot.npc(INDEX);
    if (n === undefined) return idle();
    talked = ticks;
    return bot.talkTo(n);
}
export function onTick(): Action {
    ticks++;
    if (finished === "yes") return idle();
    if (tried === 0) return next();
    if (${opened}) {
        found = \`ok\\n\${joined(texts)}\`;
        finished = "yes";
        return idle();
    }
    // A fight (the wilderness's NPCs attack at any level) ends the conversation: the path is tried again after it.
    if (bot.inCombat) {
        fought = true;
        return idle();
    }
    if (fought) {
        fought = false;
        queue.unshift(path);
        tried--;
        return next();
    }
    const menu = bot.menu;
    if (clear) {
        if (menu.length > 0 && quiet < ${String(QUIET)}) {
            quiet++;
            return idle();
        }
        clear = false;
        quiet = 0;
    }
    if (menu.length > 0) {
        quiet = 0;
        // A menu left open by the path before: the talk cancels it.
        if (talked < 0) return talk();
        if (step < path.length) {
            const o = path[step];
            step++;
            if (o >= menu.length) return next();
            texts.push(menu[o]);
            clear = true;
            return bot.answer(o);
        }
        tree = \`\${tree}[\${joined(texts)}] \${joined(menu)}\\n\\n\`;
        if (path.length < ${String(DEPTH)}) {
            let i = 0;
            while (i < menu.length) {
                queue.push([...path, i]);
                i++;
            }
        }
        return next();
    }
    // An NPC's line keeps the path going: a long speech before the menu is not its end; nor is a talk not yet answered
    // (the keeper wandered behind its counter), sent again until it is.
    if (heard || step > 0) quiet++;
    for (const m of bot.messages)
        if (!m.includes("busy")) {
            quiet = 0;
            heard = true;
        }
    if (quiet > ${String(QUIET)}) {
        tree = \`\${tree}[\${joined(texts)}] ends\\n\\n\`;
        return next();
    }
    // A talk answered is not sent again, or a speech with no menu would start over.
    if (step === 0 && !heard && (talked < 0 || ticks - talked >= 8)) return talk();
    return idle();
}
export const scriptConfig = {lab: {start: ${start}, ${STRONG}${quests ? ', quests: "done"' : ""}${Object.keys(cache).length > 0 ? `, cache: ${JSON.stringify(cache)}` : ""}}};
`;
}

/** A character's cache, by key, as a lab start sets it. */
type Cache = Record<string, number>;

/**
 * The cache a keeper's shop wants beyond the quests, by NPC id: the Chamber Guardian's opens at mage arena stage 4
 * (Chamber_Guardian.java:57).
 */
const STATES: Record<number, Cache> = {784: {mage_arena: 4}};

/**
 * What opened an NPC: the answers, in the order its menus asked them, and whether every quest was done and what the
 * cache held.
 */
interface Found {
    id: number;
    kind: "shop" | "bank";
    answers: string[];
    quests: boolean;
    cache?: Cache;
    opens: boolean;
}

interface Target {
    npc: PlacedNpc;
    kind: "shop" | "bank";
}

/** Each target's answers on `realm`, its paths tried as a new character, or with every quest done. */
async function scan(realm: Realm, targets: readonly Target[], quests: boolean): Promise<(string[] | null)[]> {
    const cases: Case[] = targets.map((t, k) => ({
        name: caseName(k),
        src: scanScript(t.npc.index, t.kind, startOf(t.npc), quests, quests ? (STATES[t.npc.id] ?? {}) : {}),
    }));
    const bots = await runCases(realm, cases, TICKS);
    return bots.map((b, k) => {
        const found = variable(b, "found") ?? "";
        if (variable(b, "finished") !== "yes")
            console.warn(`${realm}: ${describe(targets[k])} not done in ${String(TICKS)} ticks`);
        if (b.stopped !== null) console.warn(`${realm}: ${describe(targets[k])} stopped: ${b.stopped}`);
        if (!found.startsWith("ok")) {
            console.warn(
                `${realm}: ${describe(targets[k])} opens nothing${quests ? " with every quest done" : ""}:\n${variable(b, "tree") ?? ""}`,
            );
            return null;
        }
        return found
            .split("\n")
            .slice(1)
            .filter((t) => t !== "");
    });
}

const describe = (t: Target) =>
    `${t.kind} of NPC ${String(t.npc.id)} #${String(t.npc.index)} at (${String(t.npc.x)}, ${String(t.npc.y)})`;

async function realmOpeners(realm: Realm): Promise<Found[]> {
    const o = await worldOpeners(realm);
    const targets: Target[] = [
        ...o.shops.map((npc) => ({npc, kind: "shop" as const})),
        ...o.bankers.filter((b) => b.inBank).map((npc) => ({npc, kind: "bank" as const})),
    ];
    const fresh = await scan(realm, targets, false);
    const locked = targets.filter((_, k) => fresh[k] === null);
    const done = locked.length > 0 ? await scan(realm, locked, true) : [];
    const out = new Map<string, Found>();
    targets.forEach((t, k) => {
        const answers = fresh[k] ?? done[locked.indexOf(t)] ?? null;
        const key = `${t.kind} ${String(t.npc.id)}`;
        const was = out.get(key);
        const f: Found = {
            id: t.npc.id,
            kind: t.kind,
            answers: answers ?? [],
            quests: fresh[k] === null && answers !== null,
            ...(fresh[k] === null && answers !== null && t.npc.id in STATES ? {cache: STATES[t.npc.id]} : {}),
            opens: answers !== null,
        };
        if (was && JSON.stringify(was) !== JSON.stringify(f)) {
            // Two spawns of one NPC answered apart: every answer either takes, the opening one first.
            const answers = [...(was.opens ? was.answers : []), ...f.answers.filter((a) => !was.answers.includes(a))];
            out.set(key, {...was, answers, quests: was.quests && f.quests, opens: was.opens || f.opens});
        } else out.set(key, f);
    });
    return [...out.values()].sort((a, b) => a.kind.localeCompare(b.kind) || a.id - b.id);
}

if (import.meta.main) {
    const all: Record<string, Found[]> = {};
    for (const realm of REALMS) all[realm] = await realmOpeners(realm);
    const rows = (fs: Found[]) => fs.map((f) => `    ${JSON.stringify(f)}`).join(",\n");
    writeFileSync(
        new URL("./openers.json", import.meta.url),
        `{\n${REALMS.map((r) => `  "${r}": [\n${rows(all[r])}\n  ]`).join(",\n")}\n}\n`,
    );
}
