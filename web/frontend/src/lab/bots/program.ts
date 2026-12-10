// A hosted bot's program: workflows, each a priority list of rows and a "done when". A row's When only starts it; its
// Then (one action, or a call of another workflow) runs until that workflow is done, even after the When stops
// holding, unless a higher row interrupts it, after which it resumes. Each evaluation goes from the main workflow down
// the chain of running calls, so a parent's rows are always checked before its child's: the main workflow's top rows
// interrupt anything nested below them.
//
// A condition is clauses, all or any of which must hold. A clause is "[property] of [subject] [operator] [value]", a
// named condition (the program's, or a shipped one), or a group. An evaluation reads facts of the bot (`BotView`) and
// nothing else, so it need only run again when a fact it read changed (`watch`, `changedFact`): the same behaviour as
// evaluating every tick, and a stuck bot costs nothing.
//
// Everything here is plain data (JSON) and pure functions, so it can move to the map renderer or the daemon.

/** A built-in area, a spot of the map, a tile, the nearest bank, or the nearest shop selling one of some items. */
export type Place = {spot: string} | {x: number; y: number} | {area: Area} | {shop: string[]};
export type Area = "bank" | "wilderness";

/**
 * A value in a slot: a named list or place of the program's, one name, a tile, a built-in area, a number, a yes or no,
 * a parameter, the nearest shop for a list, or the price of some of a list.
 */
export type Val =
    | {list: string}
    | {name: string}
    | {place: string}
    | {tile: {x: number; y: number}}
    | {area: Area}
    | {num: number}
    | {flag: boolean}
    | {param: string}
    | {shopFor: Val}
    | {price: {n: Val; items: Val}};

export type Where = "inventory" | "equipment" | "bank" | "held";
export type Event = "progress" | "death";

/** Whom or what a property is read of. A selector that finds nothing makes its clause false. */
export type Subject =
    | {s: "self"}
    | {s: "player"}
    | {s: "attacker"}
    | {s: "target"}
    | {s: "npc"; of: Val}
    | {s: "object"; of: Val}
    | {s: "ground"; of: Val}
    | {s: "place"; place: Val};
export type SubjectKind = Subject["s"];

export type Prop =
    | "hits"
    | "hitsMax"
    | "hitsPct"
    | "level"
    | "combatLevel"
    | "distance"
    | "in"
    | "wildLevel"
    | "attackingMe"
    | "inCombat"
    | "count"
    | "holding"
    | "around"
    | "coins"
    | "freeSlots"
    | "prayer"
    | "fatigue"
    | "since"
    | "price"
    | "sold"
    | "var"
    | "param";

/** A property of a subject, and the property's own arguments. */
export interface Fact {
    p: Prop;
    of: Subject;
    skill?: string;
    base?: boolean;
    items?: Val;
    in?: Where;
    what?: "players" | "npcs";
    within?: number;
    event?: Event;
    name?: string;
}

export type FactType = "number" | "bool" | "place" | "items";
export type NumOp = "<" | "≤" | "=" | "≠" | "≥" | ">";
export type Op = NumOp | "is" | "is not" | "has" | "has not";
export type ArithOp = "+" | "−" | "×" | "÷";

/** One side of an arithmetic form: a value, a fact, a variable, or a percentage. */
export type Term = {val: Val} | {fact: Fact} | {var: string} | {pct: number};

/** A clause's value: a term, maybe with one arithmetic step. */
export interface Operand {
    t: Term;
    arith?: {op: ArithOp; by: Term};
}

export interface Clause {
    fact: Fact;
    op: Op;
    val: Operand;
}

export type CondItem = Clause | {named: string; not?: boolean; args?: Record<string, Val>} | {group: Cond};

/** All (or any) of its items hold; all of none always holds, which is "Otherwise". */
export interface Cond {
    any?: boolean;
    items: CondItem[];
    /** A named condition's parameters. */
    params?: Param[];
}

/** One tick's action. Workflows bottom out in these. */
export type Act =
    | {k: "walk"; to: Val}
    | {k: "withdraw"; n: Val; items: Val}
    | {k: "deposit"; items: Val}
    | {k: "buy"; n: Val; items: Val}
    | {k: "gather"; res: string}
    | {k: "eat"; items: Val}
    | {k: "equip"; items: Val}
    | {k: "kill"; npc: string}
    | {k: "take"; item: string}
    | {k: "set"; name: string; to: Operand}
    | {k: "add"; name: string; by: Operand}
    | {k: "fight"}
    | {k: "logout"}
    | {k: "stop"};

export type Then = {act: Act} | {call: string; args: Record<string, Val>};

export interface Row {
    id: string;
    when: Cond;
    then: Then;
}

export type ParamKind = "list" | "place" | "number" | "flag";

export interface Param {
    name: string;
    kind: ParamKind;
}

export interface Flow {
    name: string;
    params: Param[];
    rows: Row[];
    /** Holds: the workflow is done. With no items: never done. */
    done: Cond;
}

export interface Program {
    /** The workflow the bot runs. */
    main: string;
    /** Name lists (items, NPCs, objects), best first. */
    lists: Record<string, string[]>;
    places: Record<string, Place>;
    /** Named conditions; the shipped ones (SHIPPED_CONDS) are found after these. */
    conds: Record<string, Cond>;
    /** The variables' names; their values are the bot's, starting at 0. */
    vars: string[];
    /** The program's own workflows; the shipped ones (SHIPPED) are found after these. */
    flows: Record<string, Flow>;
}

/**
 * Between evaluations: the rows each running workflow has started and not yet finished, by the workflow's path from
 * the main one; and, under the path plus "#once", the set and add rows that ran since their When last failed.
 */
export type Memory = Record<string, string[]>;

/** What the bot does this tick, its values resolved. */
export type Do =
    | {k: "walk"; to: Place; name: string}
    | {k: "withdraw"; n: number; items: string[]}
    | {k: "deposit"; items: string[]}
    | {k: "buy"; n: number; items: string[]}
    | {k: "gather"; res: string}
    | {k: "eat"; items: string[]}
    | {k: "equip"; items: string[]}
    | {k: "kill"; npc: string}
    | {k: "take"; item: string}
    | {k: "set"; name: string; value: number}
    | {k: "fight"}
    | {k: "logout"}
    | {k: "stop"; why: string};

/** An action the world refused, remembered for a while so the bot tries something else or waits. */
export interface Failure {
    /** The row whose action failed: its workflow's path and its id. */
    row: string;
    /** What refused: a shop's name. */
    where: string;
    why: string;
    /** Ticks. */
    at: number;
    until: number;
}

/** A subject with its values resolved: what the view selects. */
export type RSubject =
    | {s: "self" | "player" | "attacker" | "target"}
    | {s: "npc" | "object" | "ground"; of: string[]}
    | {s: "place"; place: Place};

/** A fact with its values resolved: what the view reads. */
export interface RFact {
    p: Prop;
    of: RSubject;
    skill?: string;
    base?: boolean;
    items?: string[];
    in?: Where;
    what?: "players" | "npcs";
    within?: number;
    event?: Event;
    name?: string;
}

/** What a clause compares a fact with: a number, a yes or no, a place, or items. */
export type Rhs = number | boolean | Place | string[];

/** What the conditions and actions read of the bot and its view. */
export interface BotView {
    /** A clause's test: null when its subject is not found or the fact has no value. */
    test(f: RFact, op: Op, rhs: Rhs): boolean | null;
    /** A number fact as a value of another clause; null when there is none. */
    read(f: RFact): number | null;
    /** For display only: a change of it alone is not a reason to evaluate again. */
    show(f: RFact): string;
    hp: number;
    maxHp: number;
    invUsed: number;
    invSize: number;
    attacker: string | null;
    /** Coins as their amount; "held" is the inventory and equipment. */
    count(item: string, where: Where): number;
    /** Resources free to gather, NPCs alive, or ground items, of that name within so many tiles. */
    near(name: string, within: number): number;
    variable(name: string): number;
    /** Holding or wearing what gathers it. */
    hasTool(res: string): boolean;
    at(place: Place): boolean;
    atBank(): boolean;
    /** The shop the bot stands in and the best of `items` it sells there, or null. */
    shopHere(items: string[]): {shop: string; item: string; price: number} | null;
    /** The cheapest of `items` in a shop not remembered as failed, else in any shop; null when none sells one. */
    price(items: string[]): number | null;
    /** The walk's length in tiles, or why there is none. */
    route(place: Place): {tiles: number} | {blocked: string};
    /** The failures still remembered. */
    failures: Failure[];
}

/** An action's state this tick: met (nothing to do), run (acted on), wait (blocked for now), cant (skipped). */
export type GoalState = "met" | "run" | "wait" | "cant";

export interface Progress {
    frac?: number;
    text: string;
}

export interface ActTrace {
    state: GoalState;
    why: string;
    progress?: Progress;
}

/** A condition's result, item by item. */
export interface CondTrace {
    holds: boolean;
    any: boolean;
    items: ItemTrace[];
}

export type ItemTrace =
    | {text: string; holds: boolean}
    | {named: string; not: boolean; holds: boolean; sub: CondTrace}
    | {group: CondTrace; holds: boolean};

export interface RowTrace {
    id: string;
    when: CondTrace;
    /** The When as one line: each clause with its value. */
    cond: string;
    holds: boolean;
    /** Started on an earlier tick and not yet done: it runs whether or not its When holds. */
    started: boolean;
    /** `below`: a row above fired, so this one was not reached; its condition is still read. */
    verdict: "no" | "done" | "cant" | "fires" | "below";
    /** Firing but blocked for now (a walk with no path): it holds its place and nothing acts. */
    waiting?: boolean;
    why: string;
    progress?: Progress;
    /** This row's action failed a while ago, and that is remembered. */
    memo?: Failure;
}

export interface FrameTrace {
    flow: string;
    path: string;
    env: Env;
    rows: RowTrace[];
    done: CondTrace | null;
    fired: number | null;
}

export interface Trace {
    /** The running workflows, main first, down to the one whose row acts. */
    chain: FrameTrace[];
    act: Do | null;
}

/** A guard against malformed programs only: the editor refuses the cycles that could reach it. */
const GUARD_DEPTH = 64;

/** How far the bot sees, in tiles. */
export const VIEW = 12;

const yn = (b: boolean) => (b ? "yes" : "no");

export function clock(ticks: number, tickMs: number): string {
    const s = Math.floor((ticks * tickMs) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** A workflow's arguments, resolved: no parameter left in them. */
export type Env = Record<string, Val>;

/** A record's entry, or undefined when it has none. */
export function get<T>(r: Record<string, T>, k: string): T | undefined {
    return Object.hasOwn(r, k) ? r[k] : undefined;
}

/** The value with every parameter in it replaced by its argument; null when one has none. */
function resolve(v: Val, env: Env): Val | null {
    if ("param" in v) return get(env, v.param) ?? null;
    if ("shopFor" in v) {
        const items = resolve(v.shopFor, env);
        return items && {shopFor: items};
    }
    if ("price" in v) {
        const n = resolve(v.price.n, env);
        const items = resolve(v.price.items, env);
        return n && items && {price: {n, items}};
    }
    return v;
}

export function listOf(p: Program, v: Val, env: Env): string[] | null {
    const r = resolve(v, env);
    if (r && "name" in r) return [r.name];
    return r && "list" in r ? (get(p.lists, r.list) ?? null) : null;
}

export function placeOf(p: Program, v: Val, env: Env): {place: Place; name: string} | null {
    const r = resolve(v, env);
    if (!r) return null;
    if ("tile" in r) return {place: r.tile, name: `(${r.tile.x}, ${r.tile.y})`};
    if ("area" in r) return {place: {area: r.area}, name: r.area === "bank" ? "the nearest bank" : "the wilderness"};
    if ("shopFor" in r) {
        const items = listOf(p, r.shopFor, env);
        return items && {place: {shop: items}, name: `a shop for ${valText(r.shopFor)}`};
    }
    if ("place" in r) {
        const place = get(p.places, r.place);
        return place ? {place, name: r.place} : null;
    }
    return null;
}

function numOf(p: Program, v: Val, env: Env, view: BotView): number | null {
    const r = resolve(v, env);
    if (!r) return null;
    if ("num" in r) return r.num;
    if (!("price" in r)) return null;
    const n = numOf(p, r.price.n, env, view);
    const items = listOf(p, r.price.items, env);
    const each = items && view.price(items);
    return n == null || each == null ? null : n * each;
}

function flagOf(v: Val, env: Env): boolean | null {
    const r = resolve(v, env);
    return r && "flag" in r ? r.flag : null;
}

export const AREA_TEXT: Record<Area, string> = {bank: "Bank", wilderness: "Wilderness"};

/** A value as the editor and the trace show it. */
export function valText(v: Val, env: Env = {}): string {
    const r = "param" in v ? (get(env, v.param) ?? v) : v;
    if ("param" in r) return `(${r.param})`;
    if ("list" in r) return r.list;
    if ("name" in r) return r.name;
    if ("place" in r) return r.place;
    if ("tile" in r) return `(${r.tile.x}, ${r.tile.y})`;
    if ("flag" in r) return yn(r.flag);
    if ("area" in r) return AREA_TEXT[r.area];
    if ("shopFor" in r) return `Shop for ${valText(r.shopFor, env)}`;
    if ("price" in r) return `price of ${valText(r.price.n, env)} ${valText(r.price.items, env)}`;
    return String(r.num);
}

export function flowOf(p: Program, name: string): Flow | null {
    return get(p.flows, name) ?? get(SHIPPED, name) ?? null;
}

export function condOf(p: Program, name: string): Cond | null {
    return get(p.conds, name) ?? get(SHIPPED_CONDS, name) ?? null;
}

// The facts: a table of properties, each with the subjects it applies to and its type.

export const SKILLS = ["Attack", "Defense", "Strength", "Hits", "Woodcutting", "Mining", "Prayer"];
export const WHERES: Where[] = ["inventory", "equipment", "bank", "held"];
export const NUM_OPS: NumOp[] = ["<", "≤", "=", "≠", "≥", ">"];
export const ARITH_OPS: ArithOp[] = ["+", "−", "×", "÷"];
export const EVENTS: Event[] = ["progress", "death"];

const SELF: SubjectKind[] = ["self"];
const BEINGS: SubjectKind[] = ["self", "npc", "attacker", "target"];

export const PROPS: {
    p: Prop;
    label: string;
    type: FactType | "param";
    subjects: SubjectKind[];
    make?: Partial<Fact>;
}[] = [
    {p: "hits", label: "Hits", type: "number", subjects: BEINGS},
    {p: "hitsMax", label: "Hits max", type: "number", subjects: BEINGS},
    {p: "hitsPct", label: "Hits %", type: "number", subjects: BEINGS},
    {p: "level", label: "Skill", type: "number", subjects: SELF, make: {skill: "Attack", base: false}},
    {
        p: "combatLevel",
        label: "Combat level",
        type: "number",
        subjects: ["self", "player", "npc", "attacker", "target"],
    },
    {
        p: "distance",
        label: "Distance to",
        type: "number",
        subjects: ["player", "npc", "attacker", "target", "object", "ground", "place"],
    },
    {p: "in", label: "In", type: "place", subjects: ["self", "player", "npc", "attacker", "target"]},
    {p: "wildLevel", label: "Wilderness level", type: "number", subjects: ["self", "player"]},
    {p: "attackingMe", label: "Attacking me", type: "bool", subjects: ["player", "npc", "attacker"]},
    {p: "inCombat", label: "In combat", type: "bool", subjects: SELF},
    {p: "count", label: "Count of", type: "number", subjects: SELF, make: {items: {list: "Food"}, in: "inventory"}},
    {p: "holding", label: "Holding", type: "items", subjects: SELF, make: {in: "inventory"}},
    {
        p: "around",
        label: "Count around",
        type: "number",
        subjects: SELF,
        make: {what: "npcs", items: {name: "Goblin"}, within: 8},
    },
    {p: "coins", label: "Coins", type: "number", subjects: SELF},
    {p: "freeSlots", label: "Free slots", type: "number", subjects: SELF},
    {p: "prayer", label: "Prayer", type: "number", subjects: SELF},
    {p: "fatigue", label: "Fatigue", type: "number", subjects: SELF},
    {p: "since", label: "Minutes since", type: "number", subjects: SELF, make: {event: "progress"}},
    {p: "price", label: "Price of", type: "number", subjects: SELF, make: {items: {list: "Food"}}},
    {p: "sold", label: "Sold in a shop", type: "bool", subjects: SELF, make: {items: {list: "Food"}}},
    {p: "var", label: "Variable", type: "number", subjects: SELF, make: {name: ""}},
    {p: "param", label: "Parameter", type: "param", subjects: SELF, make: {name: ""}},
];

export const SUBJECTS: {s: SubjectKind; label: string; make: () => Subject}[] = [
    {s: "self", label: "self", make: () => ({s: "self"})},
    {s: "player", label: "nearest player", make: () => ({s: "player"})},
    {s: "npc", label: "nearest NPC of", make: () => ({s: "npc", of: {name: "Goblin"}})},
    {s: "attacker", label: "my attacker", make: () => ({s: "attacker"})},
    {s: "target", label: "my target", make: () => ({s: "target"})},
    {s: "object", label: "nearest object of", make: () => ({s: "object", of: {name: "Willow"}})},
    {s: "ground", label: "nearest ground item of", make: () => ({s: "ground", of: {name: "Coins"}})},
    {s: "place", label: "place", make: () => ({s: "place", place: {area: "bank"}})},
];

const propOf = (p: Prop) => PROPS.find((x) => x.p === p) ?? PROPS[0];

/** A fresh fact of a property, on the first subject it applies to unless `of` is one. */
export function makeFact(p: Prop, of?: Subject): Fact {
    const row = propOf(p);
    const subject =
        of && row.subjects.includes(of.s) ? of : (SUBJECTS.find((x) => x.s === row.subjects[0])?.make() ?? {s: "self"});
    return {p, of: subject, ...row.make};
}

const PARAM_TYPE: Record<ParamKind, FactType> = {number: "number", flag: "bool", place: "place", list: "items"};

/** A fact's type; a parameter's is its kind's, looked up in the parameters it is read with. */
export function factType(f: Fact, params: Param[] = []): FactType {
    if (f.p === "param") {
        const prm = params.find((x) => x.name === f.name);
        return prm ? PARAM_TYPE[prm.kind] : "number";
    }
    const t = propOf(f.p).type;
    return t === "param" ? "number" : t;
}

/** The operators a fact of each type takes. */
export const OPS: Record<FactType, Op[]> = {
    number: NUM_OPS,
    bool: ["is", "is not"],
    place: ["is", "is not"],
    items: ["has", "has not"],
};

export type ValueKind = "number" | "fact" | "param" | "var" | "flag" | "place" | "list";

/** The kinds of value a clause on a fact of each type takes. */
export const VALUE_KINDS: Record<FactType, ValueKind[]> = {
    number: ["number", "fact", "param", "var"],
    bool: ["flag", "param"],
    place: ["place", "param"],
    items: ["list", "param"],
};

/** The kind of a value, as VALUE_KINDS names them. */
export function valueKind(o: Operand): ValueKind {
    const t = o.t;
    if ("fact" in t) return "fact";
    if ("var" in t) return "var";
    if ("pct" in t) return "number";
    const v = t.val;
    if ("param" in v) return "param";
    if ("flag" in v) return "flag";
    if ("list" in v || "name" in v) return "list";
    if ("num" in v || "price" in v) return "number";
    return "place";
}

/** Whether a clause is well typed: its subject, operator and value fit its property. */
export function clauseFits(c: Clause, params: Param[] = []): boolean {
    const type = factType(c.fact, params);
    if (!propOf(c.fact.p).subjects.includes(c.fact.of.s)) return false;
    if (!OPS[type].includes(c.op)) return false;
    if (!VALUE_KINDS[type].includes(valueKind(c.val))) return false;
    if (c.val.arith && type !== "number") return false;
    if ("fact" in c.val.t && factType(c.val.t.fact, params) !== "number") return false;
    return true;
}

/** A fresh value for a clause on a fact of `type`. */
export function defaultOperand(type: FactType): Operand {
    if (type === "bool") return {t: {val: {flag: true}}};
    if (type === "place") return {t: {val: {area: "bank"}}};
    if (type === "items") return {t: {val: {list: "Food"}}};
    return {t: {val: {num: 1}}};
}

/** A fresh clause on a fact, its operator and value the first that fit. */
export function defaultClause(fact: Fact, params: Param[] = []): Clause {
    const type = factType(fact, params);
    return {fact, op: OPS[type][type === "number" ? 4 : 0], val: defaultOperand(type)};
}

const WHERE_TEXT: Record<Where, string> = {
    inventory: "in inventory",
    equipment: "worn",
    bank: "in the bank",
    held: "held",
};
const HOLDING_TEXT: Record<Where, string> = {
    inventory: "Inventory",
    equipment: "Equipment",
    bank: "Bank",
    held: "Held items",
};

export function subjectText(s: Subject, env: Env = {}): string {
    switch (s.s) {
        case "self":
            return "self";
        case "player":
            return "nearest player";
        case "attacker":
            return "my attacker";
        case "target":
            return "my target";
        case "place":
            return valText(s.place, env);
        default:
            return `nearest ${valText(s.of, env)}`;
    }
}

const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

export function factText(f: Fact, env: Env = {}): string {
    const self = f.of.s === "self";
    const of = subjectText(f.of, env);
    const items = f.items ? valText(f.items, env) : "";
    switch (f.p) {
        case "level":
            return `${f.skill ?? ""} ${f.base ? "base" : "current"}`;
        case "distance":
            return `Distance to ${of}`;
        case "in":
            return self ? "In" : `${cap(of)} in`;
        case "attackingMe":
            return `${cap(of)} attacking me`;
        case "count":
            return `${items} ${WHERE_TEXT[f.in ?? "inventory"]}`;
        case "holding":
            return HOLDING_TEXT[f.in ?? "inventory"];
        case "around":
            return `${f.what === "players" ? "Players" : items} within ${f.within ?? 0}`;
        case "since":
            return `Minutes since ${f.event ?? "progress"}`;
        case "price":
            return `Price of ${items}`;
        case "sold":
            return `${items} sold in a shop`;
        case "var":
            return f.name === undefined || f.name === "" ? "(variable)" : f.name;
        case "param":
            return f.name ? `(${f.name})` : "(parameter)";
        default: {
            const label = propOf(f.p).label;
            return self ? label : `${label} of ${of}`;
        }
    }
}

function termText(t: Term, env: Env): string {
    if ("val" in t) return valText(t.val, env);
    if ("fact" in t) return factText(t.fact, env);
    if ("var" in t) return t.var || "(variable)";
    return `${t.pct}%`;
}

export function operandText(o: Operand, env: Env = {}): string {
    const a = termText(o.t, env);
    return o.arith ? `${a} ${o.arith.op} ${termText(o.arith.by, env)}` : a;
}

/** A literal needs no "(value)" after it in the trace. */
const literal = (o: Operand) => !o.arith && (("val" in o.t && ("num" in o.t.val || "flag" in o.t.val)) || "pct" in o.t);

/** A clause as the editor shows it: a yes or no reads as its fact, or "Not" it; a place as "In Bank". */
export function clauseText(c: Clause, env: Env = {}): string {
    const f = factText(c.fact, env);
    const t = c.val.t;
    if ("val" in t && "flag" in t.val && !c.val.arith) {
        return t.val.flag === (c.op === "is") ? f : `Not ${f.charAt(0).toLowerCase()}${f.slice(1)}`;
    }
    if (c.fact.p === "in") {
        const where = operandText(c.val, env);
        return c.op === "is" ? `${f} ${where}` : `${f.replace(/In$/, "Not in").replace(/ in$/, " not in")} ${where}`;
    }
    return `${f} ${c.op} ${operandText(c.val, env)}`;
}

/** A fact's values resolved, or null when one is missing. */
function resolveFact(p: Program, f: Fact, env: Env): RFact | null {
    const s = f.of;
    let of: RSubject;
    if (s.s === "place") {
        const pl = placeOf(p, s.place, env);
        if (!pl) return null;
        of = {s: "place", place: pl.place};
    } else if (s.s === "npc" || s.s === "object" || s.s === "ground") {
        const names = listOf(p, s.of, env);
        if (!names) return null;
        of = {s: s.s, of: names};
    } else {
        of = {s: s.s};
    }
    const r: RFact = {...f, of, items: undefined};
    if (f.items) {
        const items = listOf(p, f.items, env);
        if (!items) return null;
        r.items = items;
    } else {
        delete r.items;
    }
    return r;
}

function termNum(p: Program, t: Term, v: BotView, env: Env): number | null {
    if ("pct" in t) return t.pct / 100;
    if ("var" in t) return v.variable(t.var);
    if ("fact" in t) {
        if (t.fact.p === "param") return paramNum(p, t.fact, env, v);
        const f = resolveFact(p, t.fact, env);
        return f && v.read(f);
    }
    return numOf(p, t.val, env, v);
}

function paramNum(p: Program, f: Fact, env: Env, v: BotView): number | null {
    const r = f.name ? get(env, f.name) : undefined;
    return r ? numOf(p, r, env, v) : null;
}

function operandNum(p: Program, o: Operand, v: BotView, env: Env): number | null {
    const a = termNum(p, o.t, v, env);
    if (!o.arith || a == null) return a;
    const b = termNum(p, o.arith.by, v, env);
    if (b == null) return null;
    switch (o.arith.op) {
        case "+":
            return a + b;
        case "−":
            return a - b;
        case "×":
            return a * b;
        case "÷":
            return b === 0 ? null : a / b;
    }
}

const sum = (items: string[], f: (i: string) => number) => items.reduce((n, i) => n + f(i), 0);

/** A comparison, as every view makes it. */
export function compare(a: number | boolean, op: Op, b: number | boolean): boolean {
    switch (op) {
        case "<":
            return a < b;
        case "≤":
            return a <= b;
        case "=":
        case "is":
            return a === b;
        case "≠":
        case "is not":
            return a !== b;
        case "≥":
            return a >= b;
        default:
            return a > b;
    }
}

const fmt = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));

/** The parameters a workflow's environment names, for typing parameter facts while evaluating. */
function paramsOf(env: Env): Param[] {
    return Object.entries(env).map(([name, v]) => ({
        name,
        kind:
            "flag" in v
                ? "flag"
                : "list" in v || "name" in v
                  ? "list"
                  : "num" in v || "price" in v
                    ? "number"
                    : "place",
    }));
}

export function evalClause(p: Program, c: Clause, v: BotView, env: Env): {holds: boolean; text: string} {
    const text = clauseText(c, env);
    const type = factType(c.fact, paramsOf(env));
    const none = (why: string) => ({holds: false, text: `${text}: ${why}`});
    if (c.fact.p === "param") {
        const r = c.fact.name ? get(env, c.fact.name) : undefined;
        if (!r) return none("no value");
        if (type === "number") {
            const a = numOf(p, r, env, v);
            const b = operandNum(p, c.val, v, env);
            if (a == null || b == null) return none("no value");
            return {holds: compare(a, c.op, b), text: `${factText(c.fact, env)} ${fmt(a)} ${c.op} ${fmt(b)}`};
        }
        const a = flagOf(r, env);
        const b = "val" in c.val.t ? flagOf(c.val.t.val, env) : null;
        if (a == null || b == null) return none("no value");
        return {
            holds: compare(a, c.op, b),
            text: `${factText(c.fact, env)} ${yn(a)}${a === b ? "" : `, not ${yn(b)}`}`,
        };
    }
    const f = resolveFact(p, c.fact, env);
    if (!f) return none("no value");
    let rhs: Rhs | null;
    let shown = "";
    if (type === "number") {
        rhs = operandNum(p, c.val, v, env);
        if (rhs != null && !literal(c.val)) shown = ` (${fmt(rhs)})`;
    } else if (type === "bool") {
        rhs = "val" in c.val.t ? flagOf(c.val.t.val, env) : null;
    } else if (type === "place") {
        rhs = "val" in c.val.t ? (placeOf(p, c.val.t.val, env)?.place ?? null) : null;
    } else {
        rhs = "val" in c.val.t ? listOf(p, c.val.t.val, env) : null;
    }
    if (rhs == null) return none("no value");
    const holds = v.test(f, c.op, rhs);
    if (holds == null) return none("none");
    if (type === "number") {
        return {holds, text: `${factText(c.fact, env)} ${v.show(f)} ${c.op} ${operandText(c.val, env)}${shown}`};
    }
    if (type === "items") return {holds, text: `${text} (${v.show(f)})`};
    return {holds, text};
}

export function evalCondTrace(p: Program, c: Cond, v: BotView, env: Env, depth = 0): CondTrace {
    const items = c.items.map((it): ItemTrace => {
        if ("named" in it) {
            const named = condOf(p, it.named);
            const args = argsOf(named?.params ?? [], it.args ?? {}, env);
            const sub =
                named && depth < GUARD_DEPTH && "env" in args
                    ? evalCondTrace(p, named, v, {...env, ...args.env}, depth + 1)
                    : null;
            const holds = sub ? sub.holds !== (it.not ?? false) : false;
            return {named: it.named, not: it.not ?? false, holds, sub: sub ?? {holds: false, any: false, items: []}};
        }
        if ("group" in it) {
            const group = evalCondTrace(p, it.group, v, env, depth + 1);
            return {group, holds: group.holds};
        }
        return evalClause(p, it, v, env);
    });
    const holds = c.any ? items.some((i) => i.holds) : items.every((i) => i.holds);
    return {holds, any: c.any ?? false, items};
}

export function traceText(t: CondTrace): string {
    if (!t.items.length) return "Otherwise";
    const one = (i: ItemTrace): string => {
        if ("named" in i) return `${i.not ? "Not " : ""}${i.named}${i.holds ? " ✓" : " ✗"}`;
        if ("group" in i) return `(${traceText(i.group)})`;
        return `${i.text}${i.holds ? " ✓" : " ✗"}`;
    };
    return t.items.map(one).join(t.any ? " or " : " · ");
}

export function evalCond(p: Program, c: Cond, v: BotView, env: Env): {holds: boolean; text: string} {
    const t = evalCondTrace(p, c, v, env);
    return {holds: t.holds, text: traceText(t)};
}

/** A named condition's use, with its arguments: "Out of Food". */
export function namedText(it: {named: string; not?: boolean; args?: Record<string, Val>}, env: Env = {}): string {
    const args = Object.values(it.args ?? {}).map((a) => valText(a, env));
    return [`${it.not ? "Not: " : ""}${it.named}`, ...args].join(" ");
}

/** A condition as the editor shows it, without values. */
export function condText(c: Cond, env: Env = {}): string {
    if (!c.items.length) return "Otherwise";
    return c.items
        .map((i) => {
            if ("named" in i) return namedText(i, env);
            if ("group" in i) return `(${condText(i.group, env)})`;
            return clauseText(i, env);
        })
        .join(c.any ? " or " : " and ");
}

// The actions.

/** An action with its values resolved, or the name of the value missing. */
export function resolveAct(p: Program, a: Act, env: Env, v: BotView, why: string): Do | {missing: string} {
    const miss = (x: Val) => ({missing: valText(x, env)});
    switch (a.k) {
        case "walk": {
            const pl = placeOf(p, a.to, env);
            return pl ? {k: "walk", to: pl.place, name: pl.name} : miss(a.to);
        }
        case "withdraw":
        case "buy": {
            const items = listOf(p, a.items, env);
            const n = numOf(p, a.n, env, v);
            if (!items) return miss(a.items);
            return n == null ? miss(a.n) : {k: a.k, n, items};
        }
        case "deposit":
        case "eat":
        case "equip": {
            const items = listOf(p, a.items, env);
            return items ? {k: a.k, items} : miss(a.items);
        }
        case "set":
        case "add": {
            if (!a.name) return {missing: "the variable"};
            const o = a.k === "set" ? a.to : a.by;
            const x = operandNum(p, o, v, env);
            if (x == null) return {missing: operandText(o, env)};
            return {k: "set", name: a.name, value: a.k === "set" ? x : v.variable(a.name) + x};
        }
        case "gather":
            return {k: "gather", res: a.res};
        case "kill":
            return {k: "kill", npc: a.npc};
        case "take":
            return {k: "take", item: a.item};
        case "fight":
        case "logout":
            return {k: a.k};
        case "stop":
            return {k: "stop", why};
    }
}

const held = (v: BotView, items: string[]) => sum(items, (i) => v.count(i, "held"));

export function evalDo(d: Do, v: BotView): ActTrace {
    const pack = {frac: v.invUsed / v.invSize, text: `${v.invUsed}/${v.invSize}`};
    switch (d.k) {
        case "walk": {
            if (v.at(d.to)) return {state: "met", why: "there"};
            const r = v.route(d.to);
            if ("blocked" in r) return {state: "wait", why: r.blocked};
            return {state: "run", why: `to ${d.name}`, progress: {text: `${r.tiles} tiles`}};
        }
        case "withdraw": {
            const h = held(v, d.items);
            if (h >= d.n) return {state: "met", why: `holding ${h}`};
            if (!v.atBank()) return {state: "cant", why: "not at a bank"};
            const item = d.items.find((i) => v.count(i, "bank") > 0);
            if (!item) return {state: "cant", why: "none in the bank"};
            if (v.invUsed >= v.invSize) return {state: "cant", why: "inventory full"};
            return {state: "run", why: `withdrawing ${item}`, progress: {frac: h / d.n, text: `${h}/${d.n}`}};
        }
        case "deposit": {
            const h = sum(d.items, (i) => v.count(i, "inventory"));
            if (h === 0) return {state: "met", why: "none held"};
            if (!v.atBank()) return {state: "cant", why: "not at a bank"};
            return {state: "run", why: `depositing ${h}`, progress: pack};
        }
        case "buy": {
            const h = held(v, d.items);
            if (h >= d.n) return {state: "met", why: `holding ${h}`};
            const offer = v.shopHere(d.items);
            if (!offer) return {state: "cant", why: "not at a shop that sells one"};
            const coins = v.count("Coins", "inventory");
            if (coins < offer.price) return {state: "cant", why: `${offer.item} costs ${offer.price} coins`};
            if (v.invUsed >= v.invSize) return {state: "cant", why: "inventory full"};
            return {state: "run", why: `buying ${offer.item} at ${offer.shop}`};
        }
        case "gather":
            if (!v.hasTool(d.res)) return {state: "cant", why: `no ${toolOf(d.res)}`};
            if (v.invUsed >= v.invSize) return {state: "cant", why: "inventory full"};
            if (v.near(d.res, VIEW) === 0) return {state: "cant", why: `no ${d.res} free`};
            return {state: "run", why: `nearest ${d.res}`, progress: pack};
        case "eat": {
            const item = d.items.find((i) => v.count(i, "inventory") > 0);
            if (!item) return {state: "cant", why: "none left"};
            if (v.hp >= v.maxHp) return {state: "met", why: "HP full"};
            return {state: "run", why: item, progress: {frac: v.hp / v.maxHp, text: `HP ${v.hp}/${v.maxHp}`}};
        }
        case "equip": {
            const on = d.items.find((i) => v.count(i, "equipment") > 0);
            if (on) return {state: "met", why: `wearing ${on}`};
            const item = d.items.find((i) => v.count(i, "inventory") > 0);
            return item ? {state: "run", why: item} : {state: "cant", why: "none held"};
        }
        case "kill":
            return v.near(d.npc, VIEW) > 0
                ? {state: "run", why: `nearest ${d.npc}`}
                : {state: "cant", why: `no ${d.npc} in view`};
        case "take":
            return v.near(d.item, VIEW) > 0 ? {state: "run", why: `nearest ${d.item}`} : {state: "cant", why: "none"};
        case "set":
            return {state: "run", why: `${d.name} = ${fmt(d.value)}`};
        case "fight":
            return v.attacker == null ? {state: "met", why: "not in combat"} : {state: "run", why: "fighting"};
        case "logout":
            return {state: "run", why: "logging out"};
        case "stop":
            return {state: "run", why: "stopping"};
    }
}

// Evaluation.

/** The memory without a finished row, nor anything its call had started. */
function forget(mem: Memory, path: string, rowId: string): Memory {
    const sub = `${path}/${rowId}`;
    const out = Object.fromEntries(
        Object.entries(mem).filter(([k]) => k !== sub && k !== `${sub}#once` && !k.startsWith(`${sub}/`)),
    );
    out[path] = (get(out, path) ?? []).filter((id) => id !== rowId);
    return out;
}

function setOnce(mem: Memory, path: string, rowId: string, on: boolean): Memory {
    const key = `${path}#once`;
    const ids = get(mem, key) ?? [];
    if (ids.includes(rowId) === on) return mem;
    return {...mem, [key]: on ? [...ids, rowId] : ids.filter((i) => i !== rowId)};
}

/** Arguments resolved in the caller's environment, or the name of the one missing. */
function argsOf(params: Param[], args: Record<string, Val>, env: Env): {env: Env} | {missing: string} {
    const out: Env = {};
    for (const prm of params) {
        const a = get(args, prm.name);
        const r = a ? resolve(a, env) : null;
        if (!r) return {missing: prm.name};
        out[prm.name] = r;
    }
    return {env: out};
}

function evalFrame(
    p: Program,
    flow: Flow,
    env: Env,
    path: string,
    depth: number,
    v: BotView,
    memory: Memory,
): {act: Do | null; chain: FrameTrace[]; memory: Memory} {
    let mem = memory;
    const frame: FrameTrace = {
        flow: flow.name,
        path,
        env,
        rows: [],
        done: flow.done.items.length ? evalCondTrace(p, flow.done, v, env) : null,
        fired: null,
    };
    let act: Do | null = null;
    let sub: FrameTrace[] = [];
    for (const [i, row] of flow.rows.entries()) {
        const when = evalCondTrace(p, row.when, v, env);
        const started = get(mem, path)?.includes(row.id) ?? false;
        const t: RowTrace = {
            id: row.id,
            when,
            cond: traceText(when),
            holds: when.holds,
            started,
            verdict: "no",
            why: "",
        };
        const memo = v.failures.find((f) => f.row === `${path}/${row.id}`);
        if (memo) t.memo = memo;
        frame.rows.push(t);
        const then = row.then;
        const once = "act" in then && (then.act.k === "set" || then.act.k === "add");
        if (once && !when.holds) mem = setOnce(mem, path, row.id, false);
        if (frame.fired != null) {
            t.verdict = "below";
            continue;
        }
        if (!when.holds && !started) continue;
        if ("act" in then) {
            if (once && get(mem, `${path}#once`)?.includes(row.id)) {
                t.verdict = "done";
                t.why = "done";
                continue;
            }
            const d = resolveAct(p, then.act, env, v, condText(row.when, env));
            if ("missing" in d) {
                t.verdict = "cant";
                t.why = `no value for ${d.missing}`;
                continue;
            }
            const a = evalDo(d, v);
            t.why = a.why;
            if (a.state === "met") {
                t.verdict = "done";
            } else if (a.state === "cant") {
                t.verdict = "cant";
            } else {
                t.verdict = "fires";
                t.waiting = a.state === "wait";
                t.progress = a.progress;
                frame.fired = i;
                if (a.state === "run") act = d;
                if (once) mem = setOnce(mem, path, row.id, true);
            }
            continue;
        }
        const callee = flowOf(p, then.call);
        if (!callee || depth >= GUARD_DEPTH) {
            t.verdict = "cant";
            t.why = callee ? "nested too deep" : `no workflow ${then.call}`;
            continue;
        }
        const args = argsOf(callee.params, then.args, env);
        if ("missing" in args) {
            t.verdict = "cant";
            t.why = `no value for ${args.missing}`;
            continue;
        }
        const calleeEnv = args.env;
        const done = callee.done.items.length > 0 && evalCondTrace(p, callee.done, v, calleeEnv).holds;
        if (done) {
            mem = forget(mem, path, row.id);
            t.started = false;
            t.verdict = "done";
            t.why = "done";
            continue;
        }
        const r = evalFrame(p, callee, calleeEnv, `${path}/${row.id}`, depth + 1, v, mem);
        mem = r.memory;
        const last = r.chain.at(-1);
        const firedRow = last?.fired != null ? last.rows[last.fired] : undefined;
        if (!firedRow) {
            t.verdict = "cant";
            t.why = `${callee.name}: nothing to do`;
            continue;
        }
        if (!started) mem = {...mem, [path]: [...(get(mem, path) ?? []), row.id]};
        t.started = true;
        t.verdict = "fires";
        t.waiting = firedRow.waiting;
        t.why = firedRow.why;
        t.progress = firedRow.progress;
        frame.fired = i;
        sub = r.chain;
        act = r.act;
    }
    return {act, chain: [frame, ...sub], memory: mem};
}

/** One evaluation from the main workflow down, and the memory after it. */
export function evaluate(p: Program, v: BotView, memory: Memory): {trace: Trace; memory: Memory} {
    const main = flowOf(p, p.main);
    if (!main) return {trace: {chain: [], act: null}, memory};
    const r = evalFrame(p, main, {}, "", 0, v, memory);
    return {trace: {chain: r.chain, act: r.act}, memory: r.memory};
}

// Evaluating on change.

/** The facts an evaluation read, each as the evaluation used it, keyed by what was read. */
export type Reads = Map<string, {prop: string; args: unknown[]; val: string}>;

/** Read for display only, or fixed: nothing decides on a change of them alone. */
const UNWATCHED = new Set(["show", "invSize"]);

/** How a decision uses a fact, where that is less than the whole of it: a route's length is shown, not decided on. */
const DECISIVE: Record<string, (r: unknown) => unknown> = {
    route: (r) => {
        const x = r as {tiles: number} | {blocked: string};
        return "tiles" in x ? "ok" : x.blocked;
    },
    failures: (r) => (r as Failure[]).map((f) => `${f.row} ${f.where}`),
};

function factValue(prop: string, r: unknown): string {
    const d = get(DECISIVE, prop);
    return JSON.stringify(d ? d(r) : r);
}

/** The view, and what an evaluation over it reads of it. */
export function watch(v: BotView): {view: BotView; reads: Reads} {
    const reads: Reads = new Map();
    const note = (prop: string, args: unknown[], r: unknown) => {
        const key = args.length ? `${prop}${JSON.stringify(args)}` : prop;
        if (!reads.has(key)) reads.set(key, {prop, args, val: factValue(prop, r)});
    };
    const view = new Proxy(v, {
        get(t, prop: string) {
            const x: unknown = Reflect.get(t, prop);
            if (UNWATCHED.has(prop)) return x;
            if (typeof x === "function") {
                return (...args: unknown[]) => {
                    const r: unknown = Reflect.apply(x, t, args);
                    note(prop, args, r);
                    return r;
                };
            }
            note(prop, [], x);
            return x;
        },
    });
    return {view, reads};
}

/** The first fact an evaluation read that now reads differently, by name; null when none does. */
export function changedFact(reads: Reads, v: BotView): string | null {
    for (const {prop, args, val} of reads.values()) {
        const x: unknown = Reflect.get(v, prop);
        const now: unknown = typeof x === "function" ? Reflect.apply(x, v, args) : x;
        if (factValue(prop, now) !== val) return readLabel(prop, args);
    }
    return null;
}

function readLabel(prop: string, args: unknown[]): string {
    const a = args[0];
    if ((prop === "test" || prop === "read") && a && typeof a === "object" && "p" in a && "of" in a) {
        const f = a as RFact;
        const label = propOf(f.p).label.toLowerCase();
        const rhs = args[2];
        if (f.p === "in" && rhs && typeof rhs === "object" && !Array.isArray(rhs)) {
            const pl = rhs as Place;
            return `in ${"area" in pl ? AREA_TEXT[pl.area] : "spot" in pl ? pl.spot : "shop" in pl ? "a shop" : "a tile"}`;
        }
        const o = f.of;
        const who =
            o.s === "self"
                ? ""
                : "of" in o
                  ? `nearest ${o.of.join(", ")}`
                  : o.s === "place"
                    ? "place"
                    : subjectText({s: o.s});
        return who ? `${label}${label.endsWith(" to") ? "" : " of"} ${who}` : label;
    }
    const name = typeof a === "string" ? a : "";
    switch (prop) {
        case "hp":
            return "HP";
        case "invUsed":
            return "inventory";
        case "count":
        case "variable":
            return name;
        case "attacker":
            return "combat";
        case "at":
        case "atBank":
        case "shopHere":
            return "position";
        case "near":
            return `${name} in view`;
        case "hasTool":
            return "tools";
        case "price":
            return "shops";
        case "route":
            return "path";
        case "failures":
            return "memory";
        default:
            return prop;
    }
}

// Checks and references.

/** The workflows `name` calls, directly. */
export function callsOf(p: Program, name: string): string[] {
    return (flowOf(p, name)?.rows ?? []).flatMap((r) => ("call" in r.then ? [r.then.call] : []));
}

/** Whether `from` is reached by following calls from `to`: a call from `from` to `to` would be a cycle. */
export function wouldCycle(p: Program, from: string, to: string): boolean {
    return reaches(to, from, (f) => callsOf(p, f));
}

/** The named conditions a condition uses, directly. */
export function condRefs(c: Cond): string[] {
    return c.items.flatMap((i) => ("named" in i ? [i.named] : "group" in i ? condRefs(i.group) : []));
}

/** Whether using named condition `to` inside named condition `from` would make a cycle. */
export function condWouldCycle(p: Program, from: string, to: string): boolean {
    return reaches(to, from, (n) => condRefs(condOf(p, n) ?? {items: []}));
}

function reaches(start: string, goal: string, next: (n: string) => string[]): boolean {
    const seen = new Set<string>();
    const stack = [start];
    while (stack.length) {
        const f = stack.pop() ?? "";
        if (f === goal) return true;
        if (seen.has(f)) continue;
        seen.add(f);
        stack.push(...next(f));
    }
    return false;
}

const allFlows = (p: Program) => [
    ...Object.values(p.flows),
    ...Object.values(SHIPPED).filter((f) => !Object.hasOwn(p.flows, f.name)),
];
const allConds = (p: Program) => [
    ...Object.values(p.conds),
    ...Object.entries(SHIPPED_CONDS)
        .filter(([k]) => !Object.hasOwn(p.conds, k))
        .map(([, c]) => c),
];

/** How many rows call workflow `name`. */
export function flowUses(p: Program, name: string): number {
    return allFlows(p).reduce((n, f) => n + f.rows.filter((r) => "call" in r.then && r.then.call === name).length, 0);
}

/** How many Whens, Done whens and named conditions use named condition `name`. */
export function condUses(p: Program, name: string): number {
    const conds = [...allFlows(p).flatMap((f) => [f.done, ...f.rows.map((r) => r.when)]), ...allConds(p)];
    return conds.reduce((n, c) => n + condRefs(c).filter((r) => r === name).length, 0);
}

// The catalogue.

export interface ResKind {
    name: string;
    verb: string;
    loot: string;
}

export const RESOURCES: ResKind[] = [
    {name: "Willow", verb: "Cut", loot: "Willow logs"},
    {name: "Oak", verb: "Cut", loot: "Oak logs"},
    {name: "Iron rock", verb: "Mine", loot: "Iron ore"},
    {name: "Copper rock", verb: "Mine", loot: "Copper ore"},
];

export const toolOf = (res: string) => (RESOURCES.find((r) => r.name === res)?.verb === "Mine" ? "pickaxe" : "axe");

export const FOODS = ["Shark", "Lobster", "Trout", "Shrimps"];
export const HEALS: Record<string, number> = {Shark: 20, Lobster: 12, Trout: 7, Shrimps: 3};
export const METALS = ["Rune", "Adamant", "Mithril", "Steel", "Iron", "Bronze"];
export const AXES = METALS.map((m) => `${m} axe`);
export const PICKAXES = ["Iron pickaxe", "Bronze pickaxe"];
export const TOOLS = [...AXES, ...PICKAXES];
export const NPCS = ["Goblin", "Mugger"];
export const GROUND_ITEMS = ["Coins"];
export const OBJECTS = RESOURCES.map((r) => r.name);
export const ITEMS = [...FOODS, ...RESOURCES.map((r) => r.loot), ...TOOLS, "Coins"];

/** The actions the editor offers; walking, the bank's and buying are the shipped workflows'. */
export const ACT_KINDS: Act["k"][] = [
    "gather",
    "eat",
    "equip",
    "kill",
    "take",
    "set",
    "add",
    "fight",
    "logout",
    "stop",
];

export const ACT_LABEL: Record<Act["k"], string> = {
    walk: "Step toward",
    withdraw: "Withdraw",
    deposit: "Deposit",
    buy: "Buy",
    gather: "Gather",
    eat: "Eat",
    equip: "Equip",
    kill: "Attack",
    take: "Take",
    set: "Set",
    add: "Add to",
    fight: "Fight back",
    logout: "Log out",
    stop: "Stop and say why",
};

/** The palette's actions: gathering split by its verb. */
export const PALETTE_ACTS = ["Cut", "Mine", ...ACT_KINDS.filter((k) => k !== "gather")];

export function paletteAct(k: string): Act {
    if (k === "Cut" || k === "Mine") return {k: "gather", res: RESOURCES.find((r) => r.verb === k)?.name ?? "Willow"};
    return defaultAct(k as Act["k"]);
}

export const paletteLabel = (k: string) => (k === "Cut" || k === "Mine" ? k : ACT_LABEL[k as Act["k"]]);

export function defaultAct(k: Act["k"]): Act {
    switch (k) {
        case "walk":
            return {k, to: {area: "bank"}};
        case "withdraw":
        case "buy":
            return {k, n: {num: 5}, items: {list: "Food"}};
        case "deposit":
        case "eat":
        case "equip":
            return {k, items: {list: "Food"}};
        case "gather":
            return {k, res: "Willow"};
        case "kill":
            return {k, npc: "Goblin"};
        case "take":
            return {k, item: "Coins"};
        case "set":
            return {k, name: "", to: {t: {val: {num: 0}}}};
        case "add":
            return {k, name: "", by: {t: {val: {num: 1}}}};
        default:
            return {k};
    }
}

export function defaultArg(kind: ParamKind): Val {
    if (kind === "list") return {list: "Food"};
    if (kind === "place") return {area: "bank"};
    if (kind === "flag") return {flag: false};
    return {num: 1};
}

/** A Then as one line of text: "Eat Food", "Cut Willow", "Have 5 Food, Equipped: no". */
export function thenText(t: Then, env: Env = {}): string {
    if ("call" in t) {
        const args = Object.entries(t.args);
        const plain = args.filter(([, a]) => !("flag" in a)).map(([, a]) => valText(a, env));
        const flags = args.filter(([, a]) => "flag" in a).map(([k, a]) => `, ${k}: ${valText(a, env)}`);
        return [t.call, ...plain].join(" ") + flags.join("");
    }
    const a = t.act;
    switch (a.k) {
        case "gather":
            return `${RESOURCES.find((r) => r.name === a.res)?.verb ?? "Gather"} ${a.res}`;
        case "eat":
        case "deposit":
        case "equip":
            return `${ACT_LABEL[a.k]} ${valText(a.items, env)}`;
        case "withdraw":
        case "buy":
            return `${ACT_LABEL[a.k]} ${valText(a.n, env)} ${valText(a.items, env)}`;
        case "walk":
            return `${ACT_LABEL[a.k]} ${valText(a.to, env)}`;
        case "kill":
            return `${ACT_LABEL[a.k]} ${a.npc}`;
        case "take":
            return `${ACT_LABEL[a.k]} ${a.item}`;
        case "set":
            return `Set ${a.name || "(variable)"} to ${operandText(a.to, env)}`;
        case "add":
            return `Add ${operandText(a.by, env)} to ${a.name || "(variable)"}`;
        default:
            return ACT_LABEL[a.k];
    }
}

// The shipped workflows and conditions, and the templates.

let nextId = 0;
export const rowId = () => `r${++nextId}`;

const SELF_S: Subject = {s: "self"};
const self = (p: Prop, more: Partial<Fact> = {}): Fact => ({p, of: SELF_S, ...more});

/** Clauses, built tersely. */
export const C = {
    num: (fact: Fact, op: NumOp, t: Term, arith?: Operand["arith"]): Clause => ({
        fact,
        op,
        val: arith ? {t, arith} : {t},
    }),
    is: (fact: Fact, yes = true): Clause => ({fact, op: "is", val: {t: {val: {flag: yes}}}}),
    has: (where: Where, items: Val, yes = true): Clause => ({
        fact: self("holding", {in: where}),
        op: yes ? "has" : "has not",
        val: {t: {val: items}},
    }),
    at: (place: Val): Clause => ({fact: self("in"), op: "is", val: {t: {val: place}}}),
};
const all = (...items: CondItem[]): Cond => ({items});
const any = (...items: CondItem[]): Cond => ({any: true, items});
const OTHERWISE: Cond = {items: []};
const num = (n: number): Term => ({val: {num: n}});
const named = (name: string, args?: Record<string, Val>): CondItem => (args ? {named: name, args} : {named: name});

const row = (when: Cond, then: Then): Row => ({id: rowId(), when, then});
const call = (name: string, args: Record<string, Val> = {}): Then => ({call: name, args});
const act = (a: Act): Then => ({act: a});
const BANK: Val = {area: "bank"};
const N: Val = {param: "N"};
const ITEMS_P: Val = {param: "Items"};
const nearest = (s: "npc" | "object" | "ground", name: string): Fact => ({p: "distance", of: {s, of: {name}}});

/**
 * The conditions that come with every program: what built-in conditions would otherwise be, made of clauses like any
 * other. Editing one makes the program's own copy.
 */
export const SHIPPED_CONDS: Record<string, Cond> = {
    "Inventory full": all(C.num(self("freeSlots"), "=", num(0))),
    "Low HP": all(C.num(self("hitsPct"), "<", num(50))),
    "Low on food": {
        params: [{name: "Food", kind: "list"}],
        items: [C.num(self("count", {items: {param: "Food"}, in: "inventory"}), "<", num(3))],
    },
    "Out of": {params: [{name: "Items", kind: "list"}], items: [C.has("inventory", ITEMS_P, false)]},
    "Being attacked": all(C.is({p: "attackingMe", of: {s: "attacker"}})),
    "Player near in wilderness": all(
        C.num({p: "distance", of: {s: "player"}}, "≤", num(8)),
        C.at({area: "wilderness"}),
    ),
};

export const isShippedCond = (name: string) => Object.hasOwn(SHIPPED_CONDS, name);

/** The workflows that come with every program, read only: what built-in goals would otherwise be. */
export const SHIPPED: Record<string, Flow> = {
    Have: {
        name: "Have",
        params: [
            {name: "N", kind: "number"},
            {name: "Items", kind: "list"},
            {name: "Equipped", kind: "flag"},
        ],
        done: all(C.num(self("count", {items: ITEMS_P, in: "held"}), "≥", {val: N}), {
            group: any(C.is(self("param", {name: "Equipped"}), false), C.has("equipment", ITEMS_P)),
        }),
        rows: [
            {
                id: "equip",
                when: all(C.num(self("count", {items: ITEMS_P, in: "held"}), "≥", {val: N})),
                then: act({k: "equip", items: ITEMS_P}),
            },
            {id: "bank", when: all(C.has("bank", ITEMS_P)), then: call("Bank: withdraw", {N, Items: ITEMS_P})},
            {
                id: "buy",
                when: all(C.num(self("coins"), "≥", {fact: self("price", {items: ITEMS_P})}, {op: "×", by: {val: N}})),
                then: call("Buy", {N, Items: ITEMS_P}),
            },
            {
                id: "earn",
                when: all(C.is(self("sold", {items: ITEMS_P}))),
                then: call("Have coins", {Amount: {price: {n: N, items: ITEMS_P}}}),
            },
        ],
    },
    "Bank: withdraw": {
        name: "Bank: withdraw",
        params: [
            {name: "N", kind: "number"},
            {name: "Items", kind: "list"},
        ],
        done: all(C.num(self("count", {items: ITEMS_P, in: "held"}), "≥", {val: N})),
        rows: [
            {id: "withdraw", when: all(C.at(BANK)), then: act({k: "withdraw", n: N, items: ITEMS_P})},
            {id: "go", when: OTHERWISE, then: call("Walk to", {Place: BANK})},
        ],
    },
    "Bank: deposit": {
        name: "Bank: deposit",
        params: [{name: "Items", kind: "list"}],
        done: all(named("Out of", {Items: ITEMS_P})),
        rows: [
            {id: "deposit", when: all(C.at(BANK)), then: act({k: "deposit", items: ITEMS_P})},
            {id: "go", when: OTHERWISE, then: call("Walk to", {Place: BANK})},
        ],
    },
    Buy: {
        name: "Buy",
        params: [
            {name: "N", kind: "number"},
            {name: "Items", kind: "list"},
        ],
        done: all(C.num(self("count", {items: ITEMS_P, in: "held"}), "≥", {val: N})),
        rows: [
            {id: "buy", when: all(C.at({shopFor: ITEMS_P})), then: act({k: "buy", n: N, items: ITEMS_P})},
            {id: "go", when: OTHERWISE, then: call("Walk to", {Place: {shopFor: ITEMS_P}})},
        ],
    },
    "Walk to": {
        name: "Walk to",
        params: [{name: "Place", kind: "place"}],
        done: all(C.at({param: "Place"})),
        rows: [{id: "walk", when: OTHERWISE, then: act({k: "walk", to: {param: "Place"}})}],
    },
};

export const isShipped = (name: string) => Object.hasOwn(SHIPPED, name);

/** The workflows a new program starts with besides its main one: ordinary workflows, edited like any other. */
function starterFlows(): Record<string, Flow> {
    return {
        "Stay fed": {
            name: "Stay fed",
            params: [{name: "Food", kind: "list"}],
            done: all(C.num(self("hitsPct"), "≥", num(80))),
            rows: [
                row(
                    all(named("Out of", {Items: {param: "Food"}})),
                    call("Have", {N: {num: 5}, Items: {param: "Food"}, Equipped: {flag: false}}),
                ),
                row(OTHERWISE, act({k: "eat", items: {param: "Food"}})),
            ],
        },
        "Stay safe": {
            name: "Stay safe",
            params: [],
            done: all({named: "Being attacked", not: true}, {named: "Player near in wilderness", not: true}),
            rows: [
                row(all(named("Being attacked")), act({k: "fight"})),
                row(all(named("Player near in wilderness")), call("Walk to", {Place: BANK})),
            ],
        },
        "Have coins": {
            name: "Have coins",
            params: [{name: "Amount", kind: "number"}],
            done: all(C.num(self("coins"), "≥", {val: {param: "Amount"}})),
            rows: [
                row(all(C.num(nearest("ground", "Coins"), "≤", num(VIEW))), act({k: "take", item: "Coins"})),
                row(all(C.num(nearest("npc", "Goblin"), "≤", num(VIEW))), act({k: "kill", npc: "Goblin"})),
                row(OTHERWISE, call("Walk to", {Place: {place: "Goblins"}})),
            ],
        },
    };
}

function gatherer(name: string, res: string, tools: string, worn: boolean, loot: string, spot: string): Program {
    return {
        main: name,
        lists: {
            Food: ["Shark", "Lobster", "Trout"],
            Axes: AXES,
            Pickaxes: PICKAXES,
            Logs: ["Willow logs", "Oak logs"],
            Ores: ["Iron ore", "Copper ore"],
            Coins: ["Coins"],
        },
        places: {"Willow spot": {spot: "Willows"}, "Mine spot": {spot: "Mine"}, Goblins: {spot: "Goblins"}},
        conds: {},
        vars: ["Trips"],
        flows: {
            [name]: {
                name,
                params: [],
                done: {items: []},
                rows: [
                    row(
                        all(C.has(worn ? "equipment" : "held", {list: tools}, false)),
                        call("Have", {N: {num: 1}, Items: {list: tools}, Equipped: {flag: worn}}),
                    ),
                    row(all(named("Low HP")), call("Stay fed", {Food: {list: "Food"}})),
                    row(any(named("Being attacked"), named("Player near in wilderness")), call("Stay safe")),
                    row(all(C.num(self("since", {event: "progress"}), "≥", num(5))), act({k: "stop"})),
                    row(all(named("Inventory full")), act({k: "add", name: "Trips", by: {t: num(1)}})),
                    row(all(named("Inventory full")), call("Bank: deposit", {Items: {list: loot}})),
                    row(all(C.num(nearest("object", res), "≤", num(VIEW))), act({k: "gather", res})),
                    row(OTHERWISE, call("Walk to", {Place: {place: spot}})),
                ],
            },
            ...starterFlows(),
        },
    };
}

export const TEMPLATES: Record<string, () => Program> = {
    Woodcutter: () => gatherer("Woodcutter", "Willow", "Axes", true, "Logs", "Willow spot"),
    Miner: () => gatherer("Miner", "Iron rock", "Pickaxes", false, "Ores", "Mine spot"),
};
