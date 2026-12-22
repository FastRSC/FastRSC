// What the server's quest code says of the quests, read from its sources: the quest list (QuestList's table, which
// LabCharacter.quests() answers) and each stage a plugin sets. make.ts writes the scripts' quest types from it, and
// quests.test.ts holds the stage table to it. Node only.

import {readdirSync, readFileSync} from "node:fs";
import {QUEST_STAGES} from "./quests.ts";
import {QUEST_DONE_CACHE} from "./questsDone.ts";

const ROOT = new URL("../../../../../../", import.meta.url);
const read = (path: string) => readFileSync(new URL(path, ROOT), "utf8");

/** A quest as the server lists it. */
export interface ListedQuest {
    id: number;
    name: string;
    members: boolean;
    questPoints: number;
}

/** Every quest plugin, custom quests among them, in the server's order (QuestList.plugins()). */
export function questList(): ListedQuest[] {
    return read("world/src/main/resources/fastrsc/world/quests/quest-plugins.tsv")
        .split("\n")
        .filter((l) => l !== "" && !l.startsWith("#"))
        .map((l) => {
            const [id, name, members, points] = l.split("\t");
            return {id: Number(id), name, members: members === "true", questPoints: Number(points)};
        });
}

/** Legends' Quest: a quest with a higher id is a custom one, which only a world with custom quests registers. */
export const LEGENDS_QUEST = 49;

const PLUGINS = "content/src/main/java/fastrsc/content/plugins/";
/** The plugins that set a stage they are given, the staff commands'. */
const STAFF = "/commands/";

/** Java's source without its comments and its strings' text. */
const code = (java: string) =>
    java
        .replace(/"(?:[^"\\\n]|\\.)*"/g, '""')
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .replace(/\/\/.*$/gm, "");

/** The `static final int` constants a source declares, by name. */
const intConstants = (java: string) =>
    new Map(
        [...java.matchAll(/\bstatic\s+final\s+int\s+([A-Za-z_]\w*)\s*=\s*(-?\d+)\s*;/g)].map((m): [string, number] => [
            m[1],
            Number(m[2]),
        ]),
    );

/** Each call's arguments, split at the top level, for every `name(` in the source. */
function calls(java: string, name: RegExp): string[][] {
    const out: string[][] = [];
    for (const m of java.matchAll(name)) {
        let depth = 0;
        let arg = "";
        const args: string[] = [];
        for (let i = m.index + m[0].length; i < java.length; i++) {
            const c = java[i];
            if (c === "(") depth++;
            if (c === ")" && depth-- === 0) break;
            if (c === "," && depth === 0) {
                args.push(arg.trim());
                arg = "";
            } else arg += c;
        }
        args.push(arg.trim());
        out.push(args);
    }
    return out;
}

/** Every stage a plugin sets, by quest id: the server's stages, past 0 (not started), which nothing need set. */
export function stagesSet(): Map<number, Set<number>> {
    const quests = intConstants(code(read("content-api/src/main/java/fastrsc/content/api/constants/Quests.java")));
    const files = readdirSync(new URL(PLUGINS, ROOT), {recursive: true, encoding: "utf8"}).filter((f) =>
        f.endsWith(".java"),
    );
    const sources = new Map(files.map((f) => [f, code(read(PLUGINS + f))]));
    /** A class's own constants, by its simple name: what `Class.NAME` reads. */
    const classes = new Map([...sources].map(([f, java]) => [f.replace(/^.*\/|\.java$/g, ""), intConstants(java)]));
    const out = new Map<number, Set<number>>();
    for (const [file, java] of sources) {
        if (`/${file}`.includes(STAFF)) continue;
        const own = intConstants(java);
        const mine = /\bint\s+getQuestId\s*\(\s*\)\s*\{\s*return\s+Quests\.(\w+)\s*;/.exec(java)?.[1];
        const value = (expr: string, what: string): number => {
            const [owner, name] = expr.includes(".") ? expr.split(".") : ["", expr];
            const v = /^-?\d+$/.test(expr)
                ? Number(expr)
                : expr === "this" || expr === "getQuestId()"
                  ? quests.get(mine ?? "")
                  : owner === "Quests"
                    ? quests.get(name)
                    : (owner === "" ? own : classes.get(owner))?.get(name);
            if (v === undefined)
                throw new Error(`${file}: a quest stage set with ${what} ${expr}, which the scan cannot read`);
            return v;
        };
        for (const args of calls(java, /\b(?:update|set)QuestStage\s*\(/g)) {
            const [quest, stage] = args.length === 3 ? args.slice(1) : args;
            if (args.length < 2 || args.length > 3) throw new Error(`${file}: a quest stage set of ${args.join(", ")}`);
            const id = value(quest, "the quest");
            const stages = out.get(id) ?? new Set();
            stages.add(value(stage, "the stage"));
            out.set(id, stages);
        }
    }
    return out;
}

/** Where the stage table (quests.ts) and the server's code disagree: each quest and stage one has and not the other. */
export function stageTableFaults(): string[] {
    const set = stagesSet();
    const faults: string[] = [];
    const listed = questList();
    for (const name of Object.keys(QUEST_STAGES))
        if (!listed.some((q) => q.name === name)) faults.push(`the table's ${name} is no quest of the server's`);
    for (const q of listed) {
        const table = new Set(Object.keys(QUEST_STAGES[q.name] ?? {}).map(Number));
        const server = new Set([...(set.get(q.id) ?? [])].filter((s) => s !== -1));
        for (const s of server) if (!table.has(s)) faults.push(`${q.name}: the server sets stage ${String(s)}`);
        for (const s of table) if (!server.has(s)) faults.push(`${q.name}: the server never sets stage ${String(s)}`);
    }
    return faults;
}

/** The enums' ids, by `Enum.NAME`: each constant of content-api's generated enums, its first argument. */
function enumIds(): Map<string, number> {
    const dir = "content-api/src/generated/java/fastrsc/content/api/external/";
    const out = new Map<string, number>();
    for (const f of readdirSync(new URL(dir, ROOT)).filter((f) => f.endsWith(".java"))) {
        const java = read(dir + f);
        const name = /\benum\s+(\w+)/.exec(java)?.[1];
        if (name === undefined) continue;
        for (const m of java.matchAll(/^\s*([A-Z][A-Z0-9_]*)\s*\(\s*(-?\d+)\s*[,)]/gm))
            out.set(`${name}.${m[1]}`, Number(m[2]));
    }
    return out;
}

/** Every value a plugin writes to a cache key, by key, that the scan can read: a boolean, a number. */
export function cacheWrites(): Map<string, Set<number | boolean>> {
    const files = readdirSync(new URL(PLUGINS, ROOT), {recursive: true, encoding: "utf8"}).filter(
        (f) => f.endsWith(".java") && !`/${f}`.includes(STAFF),
    );
    const sources = new Map(
        files.map((f) => [
            f,
            read(PLUGINS + f)
                .replace(/\/\*[\s\S]*?\*\//g, "")
                .replace(/^\s*\/\/.*$/gm, ""),
        ]),
    );
    const classes = new Map([...sources].map(([f, java]) => [f.replace(/^.*\/|\.java$/g, ""), intConstants(java)]));
    const enums = enumIds();
    const out = new Map<string, Set<number | boolean>>();
    for (const java of sources.values()) {
        const own = intConstants(java);
        const value = (expr: string): number | boolean | undefined => {
            if (expr === "true" || expr === "false") return expr === "true";
            if (/^-?\d+$/.test(expr)) return Number(expr);
            const id = /^(\w+\.\w+)\.id\(\)$/.exec(expr)?.[1];
            if (id !== undefined) return enums.get(id);
            const [owner, name] = expr.includes(".") ? expr.split(".") : ["", expr];
            return (owner === "" ? own : classes.get(owner))?.get(name);
        };
        for (const m of java.matchAll(/getCache\(\)\s*\.\s*(?:set|store)\(\s*"([^"]+)"\s*,\s*([^;]+?)\s*\)\s*;/g)) {
            const v = value(m[2]);
            if (v === undefined) continue;
            const values = out.get(m[1]) ?? new Set();
            values.add(v);
            out.set(m[1], values);
        }
    }
    return out;
}

/**
 * Where the done quests' cache table (questsDone.ts) and the server's code disagree: a quest it names that the server
 * has not, a stage that is no done one of the quest's, a key and value no plugin writes.
 */
export function doneCacheFaults(): string[] {
    const writes = cacheWrites();
    const listed = questList();
    const faults: string[] = [];
    for (const [name, stages = {}] of Object.entries(QUEST_DONE_CACHE)) {
        if (!listed.some((q) => q.name === name)) faults.push(`the done table's ${name} is no quest of the server's`);
        for (const [stage, keys = {}] of Object.entries(stages)) {
            const s = Number(stage);
            if (s !== -1 && !(s < 0 && name in QUEST_STAGES && s in QUEST_STAGES[name]))
                faults.push(`${name}: ${stage} is no done stage of the quest's`);
            for (const [key, v] of Object.entries(keys))
                if (writes.get(key)?.has(v) !== true) faults.push(`${name}: no plugin writes ${key} as ${String(v)}`);
        }
    }
    return faults;
}

/** A stage's place in a quest's doc: 0, its stages up, then -1 and the other ends. */
const order = (s: number) => (s < 0 ? 1000 - s : s);

/** A quest's doc comment: its quest points, and its stages as the table says them. */
function questDoc(q: ListedQuest, kimchiOnly: boolean): string[] {
    const stages: [number, string][] = [
        [0, "not started"],
        [-1, "done"],
        ...Object.entries(QUEST_STAGES[q.name] ?? {}).map(([s, what]): [number, string] => [Number(s), what]),
    ];
    const points = `${String(q.questPoints)} quest point${q.questPoints === 1 ? "" : "s"}.`;
    return [
        // The first line as the scripts' other defs have it: "/** Kimchi only:" is what the editor strikes through on Radium.
        `    /** ${kimchiOnly ? "Kimchi only: Radium has no such quest. " : ""}${points}`,
        ...stages.sort(([a], [b]) => order(a) - order(b)).map(([s, what]) => `     * - \`${String(s)}\` ${what}`),
        "     */",
    ];
}

/** The scripts' quest names: scripts/defs/quests.d.ts, the quests both realms have, and Kimchi's own in defs/kimchi/. */
export function questDeclarations(): {radium: string; kimchi: string} {
    const quests = questList();
    const names = (kimchiOnly: boolean) =>
        quests
            .filter((q) => q.id > LEGENDS_QUEST === kimchiOnly)
            .sort((a, b) => (a.name < b.name ? -1 : 1))
            .flatMap((q) => [...questDoc(q, kimchiOnly), `    readonly ${JSON.stringify(q.name)}: true;`]);
    const radium = [
        "// The quests both realms have: generated by gamedata/make.ts from the server's",
        "// quest list and the stages its quest code sets (gamedata/quests.ts).",
        "// Kimchi's own are in @fastrsc/kimchi's defs/quests.d.ts.",
        "",
        "/** A quest, as the quest list names it: hover one for its stages. */",
        "type QuestName = keyof QuestNames & string;",
        "",
        "/** The names of the quests, each with what its stages mean. */",
        "interface QuestNames {",
        ...names(false),
        "}",
        "",
    ];
    const kimchi = [
        "// The quests only Kimchi has, added to those both realms have",
        "// (@fastrsc/radium's defs/quests.d.ts): generated by gamedata/make.ts.",
        "",
        "interface QuestNames {",
        ...names(true),
        "}",
        "",
    ];
    return {radium: radium.join("\n"), kimchi: kimchi.join("\n")};
}
