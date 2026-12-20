// A transport's needs as the Route panel shows them: a gate's program (the walker's gate.rs, postfix) over the walker
// file's facts, read out by the game's names: "30 coins and no Karamja rum", "Agility 35", "Prince Ali rescue done".
// A fact of a kind without a name here keeps the walker's text for it; a gate reading a fact past the file's (one the
// hosted cut added) keeps the walker's text whole.

import type {WalkFact} from "../../world/play/walkFile.ts";
import {QUESTS} from "../../world/stock/quests.ts";
import {has, item, KIMCHI_SKILLS, SKILLS} from "../bots/gamedata/index.ts";
import type {Realm} from "../bots/lang/api.ts";

/** What a need reads of a fact: the walker file's (`WalkFact`), or the walker's own (walk_describe's, its kind named). */
export type NeedFact = Pick<WalkFact, "kindName" | "item" | "skill" | "threshold" | "key">;

const OP_TRUE = 0;
const OP_FALSE = 1;
const OP_FACT = 2;
const OP_NOT_FACT = 3;
const OP_ALL = 4;

/** A gate's program as a tree. */
export type Gate =
    {k: "const"; holds: boolean} | {k: "fact"; fact: number; not: boolean} | {k: "all" | "any"; of: Gate[]};

export function gateTree(program: readonly number[]): Gate {
    const stack: Gate[] = [];
    for (let pc = 0; pc < program.length;) {
        const op = program[pc++];
        if (op === OP_TRUE || op === OP_FALSE) stack.push({k: "const", holds: op === OP_TRUE});
        else if (op === OP_FACT || op === OP_NOT_FACT)
            stack.push({k: "fact", fact: program[pc++], not: op === OP_NOT_FACT});
        else {
            const n = program[pc++];
            stack.push({k: op === OP_ALL ? "all" : "any", of: stack.splice(stack.length - n, n)});
        }
    }
    return stack.at(0) ?? {k: "const", holds: true};
}

const same = (a: Gate, b: Gate): boolean => JSON.stringify(a) === JSON.stringify(b);

/** `gate` less what `checked` already asks: the conjuncts of `gate` that `checked` (or a conjunct of it) is. */
export function unchecked(gate: Gate, checked: Gate | null): Gate {
    if (checked === null) return gate;
    const asked = checked.k === "all" ? checked.of : [checked];
    const parts = gate.k === "all" ? gate.of : [gate];
    const left = parts.filter((p) => !asked.some((a) => same(a, p)));
    if (left.length === 0 || left.length === parts.length) return gate;
    return left.length === 1 ? left[0] : {k: "all", of: left};
}

const QUEST_NAMES = new Map(QUESTS.map(([id, name]) => [id, name.replace(/ \(members\)$/, "")]));
const quest = (id: number) => QUEST_NAMES.get(id) ?? `quest ${String(id)}`;
const STAT_NAMES: readonly string[] = [...SKILLS, ...KIMCHI_SKILLS];

/**
 * An item's name in a need, in sentence case: "Ship ticket", "Diamond", "no Karamja rum"; one word after a count or
 * "no" in lower case, as "30 coins".
 */
function named(name: string, mid: boolean): string {
    const [first, ...rest] = name.split(" ");
    const head = mid && rest.length === 0 ? first.toLowerCase() : first.charAt(0).toUpperCase() + first.slice(1);
    return [head, ...rest.map((w) => w.toLowerCase())].join(" ");
}

/** Past this many alternatives, an "or" names the first few and counts the rest. */
const ALTERNATIVES_SHOWN = 4;

/** What a fact says holds, by the game's names; null for a kind without a name here. */
function factText(f: NeedFact, realm: Realm, not: boolean): string | null {
    // An item past the realm's own (the walker file names Kimchi's on Radium too) by Kimchi's name.
    const known = has(realm, "item", f.item) ? realm : has("kimchi", "item", f.item) ? "kimchi" : null;
    const itemName = (mid = true) => named(known ? item(f.item, known).name : `item ${String(f.item)}`, mid);
    const some = (n: number) => (n === 1 ? itemName(false) : `${String(n)} ${itemName()}`);
    const neg = (s: string) => (not ? `not ${s}` : s);
    switch (f.kindName) {
        case "CARRIED_AT_LEAST":
            return not ? `under ${some(f.threshold)}` : some(f.threshold);
        case "NOT_CARRYING":
            // Carrying at most the threshold.
            if (f.threshold === 0) return not ? itemName(false) : `no ${itemName()}`;
            return not ? some(f.threshold + 1) : `at most ${some(f.threshold)}`;
        case "OWNED_AT_LEAST":
            return neg(`owns ${some(f.threshold)}`);
        case "ROOM_FOR":
            return neg(`room for ${some(f.threshold)}`);
        case "WEARING":
            return neg(`wearing ${itemName()}`);
        case "SKILL_AT_LEAST": {
            const s = `${STAT_NAMES.at(f.skill) ?? `skill ${String(f.skill)}`} ${String(f.threshold)}`;
            return not ? `under ${s}` : s;
        }
        case "TOTAL_LEVEL_AT_LEAST":
            return not ? `total level under ${String(f.threshold)}` : `total level ${String(f.threshold)}`;
        case "QUEST_POINTS_AT_LEAST":
            return not ? `under ${String(f.threshold)} quest points` : `${String(f.threshold)} quest points`;
        case "QUEST_COMPLETE":
            return `${quest(f.item)} ${not ? "not done" : "done"}`;
        case "QUEST_AT_LEAST":
            return `${quest(f.item)} ${not ? "before" : "at"} stage ${String(f.threshold)}${not ? "" : "+"}`;
        case "QUEST_EQUALS":
            return `${quest(f.item)} ${not ? "not at" : "at"} stage ${String(f.threshold)}`;
        case "CACHE_BOOL":
            // Set, or (threshold 0) not set.
            return not !== (f.threshold === 0) ? `no ${f.key}` : f.key;
        case "CACHE_INT_AT_LEAST":
            return `${f.key} ${not ? "<" : "≥"} ${String(f.threshold)}`;
        case "CACHE_INT_EQUALS":
            return `${f.key} ${not ? "≠" : "="} ${String(f.threshold)}`;
        case "NOT_CARRYING_COMBAT_GEAR":
            return not ? "combat gear" : "no combat gear";
        case "CARRYING_MELEE_WEAPON":
            return neg("a melee weapon");
        case "NOT_CARRYING_TOMB_BANNED":
            return not ? "tomb-banned items" : "no tomb-banned items";
        case "NOT_CARRYING_MAGE_ARENA_BANNED":
            return not ? "Mage Arena-banned items" : "no Mage Arena-banned items";
        case "TELEPORT_SPELLS_ALLOWED":
            return neg("teleport spells allowed");
        case "TELEPORT_JEWELLERY_ALLOWED":
            return neg("teleport jewellery allowed");
        case "MEMBERS":
            return neg("members");
        default:
            return null;
    }
}

/** A quest's or a cache value's stage a fact reads: what it is of, and how it reads at a stage or stages. */
function staged(f: NeedFact): {of: string; at: (stages: string) => string} | null {
    if (f.kindName === "QUEST_EQUALS" || f.kindName === "QUEST_AT_LEAST")
        return {of: `q${String(f.item)}`, at: (n) => `${quest(f.item)} at stage ${n}`};
    if (f.kindName === "CACHE_INT_EQUALS" || f.kindName === "CACHE_INT_AT_LEAST")
        return {of: `c${f.key}`, at: (n) => `${f.key} = ${n}`};
    return null;
}

/** "3, 4 or 5". */
const alternatives = (n: readonly number[]) =>
    n.length === 1 ? String(n[0]) : `${n.slice(0, -1).join(", ")} or ${String(n.at(-1))}`;

/**
 * The parts of an "and" or an "or" as they read, a stage's facts merged: an "or" of one quest's stages as "Biohazard
 * at stage 3, 4 or 5", an "and" of a stage at least and not the next as "essence_entrance = 1".
 */
function merged(k: "all" | "any", of: readonly Gate[], facts: readonly NeedFact[]): (Gate | string)[] {
    const out: (Gate | string)[] = [];
    const used = new Set<number>();
    of.forEach((g, i) => {
        if (used.has(i)) return;
        const f = g.k === "fact" ? facts.at(g.fact) : undefined;
        const s = f && g.k === "fact" ? staged(f) : null;
        if (s === null || f === undefined || g.k !== "fact") return void out.push(g);
        if (k === "any" && !g.not && f.kindName.endsWith("EQUALS")) {
            const stages: number[] = [];
            of.forEach((h, j) => {
                const e = h.k === "fact" && !h.not ? facts.at(h.fact) : undefined;
                if (e?.kindName === f.kindName && staged(e)?.of === s.of) {
                    stages.push(e.threshold);
                    used.add(j);
                }
            });
            return void out.push(stages.length > 1 ? s.at(alternatives(stages)) : g);
        }
        if (k === "all" && !g.not && f.kindName.endsWith("AT_LEAST")) {
            const next = of.findIndex((h, j) => {
                const e = h.k === "fact" && h.not ? facts.at(h.fact) : undefined;
                const nextStage =
                    e?.kindName === f.kindName && staged(e)?.of === s.of && e.threshold === f.threshold + 1;
                return !used.has(j) && nextStage;
            });
            if (next >= 0) {
                used.add(next);
                return void out.push(s.at(String(f.threshold)));
            }
        }
        out.push(g);
    });
    return out;
}

/** The gate read out, or null where a fact is past the file's: the caller keeps the walker's text. */
export function gateText(gate: Gate, facts: readonly NeedFact[], realm: Realm): string | null {
    return reader(facts, realm)(gate, true);
}

/**
 * The gate read out as the parts of its "and", each whole (an "or" in it unbracketed), none for a gate that always
 * holds; null where a fact is past the file's, as `gateText`.
 */
export function gateParts(gate: Gate, facts: readonly NeedFact[], realm: Realm): string[] | null {
    const say = reader(facts, realm);
    if (gate.k === "const" && gate.holds) return [];
    if (gate.k !== "all") {
        const s = say(gate, true);
        return s === null ? null : [s];
    }
    const flat = gate.of.flatMap((p) => (p.k === "all" ? p.of : [p]));
    const parts = merged("all", flat, facts).map((p) => say(p, true));
    return parts.every((p): p is string => p !== null) ? parts : null;
}

/** Whether `gate` holds for a profile's truths, a fact's each (`Walker.truths`). */
function holds(gate: Gate, truth: readonly boolean[]): boolean {
    switch (gate.k) {
        case "const":
            return gate.holds;
        case "fact":
            return (truth.at(gate.fact) ?? false) !== gate.not;
        case "all":
            return gate.of.every((g) => holds(g, truth));
        case "any":
            return gate.of.some((g) => holds(g, truth));
    }
}

/**
 * What of `gate` a profile of `truth` fails, read out: the parts of its "and" that do not hold, "Front door key";
 * null where a fact is past the file's, as `gateText`.
 */
export function lacked(gate: Gate, truth: readonly boolean[], facts: readonly NeedFact[], realm: Realm): string | null {
    const parts = gate.k === "all" ? gate.of.flatMap((p) => (p.k === "all" ? p.of : [p])) : [gate];
    const failed = parts.filter((p) => !holds(p, truth));
    const said = gateParts(failed.length === 1 ? failed[0] : {k: "all", of: failed}, facts, realm);
    return said === null ? null : said.join(" and ");
}

/** A reader of gates over `facts`: a gate as it reads, bracketed when it is not `top` and has parts. */
function reader(facts: readonly NeedFact[], realm: Realm): (g: Gate | string, top: boolean) => string | null {
    const say = (g: Gate | string, top: boolean): string | null => {
        if (typeof g === "string") return g;
        switch (g.k) {
            case "const":
                return g.holds ? "nothing" : "never";
            case "fact": {
                const f = facts.at(g.fact);
                if (f === undefined || g.fact < 0) return null;
                return (
                    factText(f, realm, g.not) ??
                    `${g.not ? "!" : ""}${f.kindName}(${f.key === "" ? String(f.item) : `"${f.key}"`} ${String(f.threshold)})`
                );
            }
            case "all":
            case "any": {
                // An "and" in an "and" reads as one, as does an "or" in an "or".
                const flat = g.of.flatMap((p) => (p.k === g.k ? p.of : [p]));
                const of = merged(g.k, flat, facts);
                const parts = of.map((p) => say(p, false));
                if (parts.some((p) => p === null)) return null;
                const more = g.k === "any" && parts.length > ALTERNATIVES_SHOWN ? parts.length - 3 : 0;
                const shown = more > 0 ? [...parts.slice(0, 3), `${String(more)} others`] : parts;
                const s = shown.join(g.k === "all" ? " and " : " or ");
                return top || flat.length < 2 ? s : `(${s})`;
            }
        }
    };
    return say;
}
