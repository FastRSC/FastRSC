// `bot` and the commands, answered from the client's view: `bot`'s facts and those of what it sees as the view reads
// them, each command as the packet it sends, and the defs' facts from the realm's game data.

import {
    defCount,
    defName,
    has,
    item as itemData,
    KIMCHI_SKILLS,
    named,
    npc as npcData,
    PRAYER_LEVELS,
    scenery as sceneryData,
    spell as spellData,
    wall as wallData,
} from "../gamedata/index.ts";
import type {ClientView, DefRef, Fact, NumOp, Packet, Ref, ViewOperand} from "../world.ts";
import type {DefKind, Realm} from "./api.ts";
import {defValue, isDef, type CompareOp, type Def, type Handle, type Host, type Operand, type Value} from "./value.ts";

const text = (v: Value): string => (typeof v === "string" ? v : "");
const number = (v: Value): number => (typeof v === "number" ? v : NaN);

/**
 * The most waypoints a walk packet carries: the custom client's frame has a u16 length counting the opcode
 * (FrameReader.java's custom framing), and the packet takes the opcode, the first tile's two u16s and two bytes for each
 * later one (Parser.java WALK_TO_POINT).
 */
export const MAX_WAYPOINTS = 1 + Math.floor((0xffff - 1 - 4) / 2);

/**
 * A walk's waypoints as its packet carries them, or why no packet does: the first tile two u16s, each later one its
 * offset from the first, a signed byte an axis, as the server reads them (Parser.java WALK_TO_POINT).
 */
export function waypoints(tiles: readonly {x: number; y: number}[]): {x: number; y: number}[] | string {
    if (tiles.length === 0) return "a walk of no tiles";
    if (tiles.length > MAX_WAYPOINTS) return `a walk of ${tiles.length} tiles, past a packet's ${MAX_WAYPOINTS}`;
    const [first] = tiles;
    for (const t of tiles) {
        if (!Number.isInteger(t.x) || !Number.isInteger(t.y) || t.x < 0 || t.y < 0 || t.x > 0xffff || t.y > 0xffff)
            return `no tile (${t.x}, ${t.y})`;
        const dx = t.x - first.x;
        const dy = t.y - first.y;
        if (dx < -128 || dx > 127 || dy < -128 || dy > 127)
            return `(${t.x}, ${t.y}) is ${dx}, ${dy} from the walk's first tile: a packet carries -128 to 127 an axis`;
    }
    return tiles.map((t) => ({x: t.x, y: t.y}));
}

const isRef = (x: unknown): x is Ref => typeof x === "object" && x != null && "kind" in x && "id" in x;
const isDefRef = (x: unknown): x is DefRef => typeof x === "object" && x != null && "def" in x && "id" in x;

/** A view's fact as a script's value: what it sees, as handles, and undefined where it found none; a def as its value. */
function value(f: Fact): Value {
    if (typeof f === "object" && "tick" in f) return Number.isNaN(f.tick) ? undefined : f;
    if (Array.isArray(f)) return (f as (string | boolean | Ref)[]).map((x) => (isRef(x) ? handle(x) : x));
    if (isDefRef(f)) return defValue(f.def, f.id);
    if (isRef(f)) return f.id < 0 ? undefined : handle(f);
    return f;
}

const REALM_NAMES: Record<Realm, string> = {radium: "Radium", kimchi: "Kimchi"};

/** Why a thing of another realm's cannot be used here. */
const onlyOn = (name: string, realm: Realm) => `${name} exists only on ${REALM_NAMES[realm]}; check bot.realm first.`;

/** A def's facts, the realm's game data; the def of a thing kept since it left view has none: "", NaN, false, none. */
export function defFact(d: Def, name: string, realm: Realm): Value {
    const none = d.id < 0;
    const defs = (ids: readonly number[]) => ids.map((id) => defValue("item", id));
    if (name === "id") return d.id;
    if (name === "name") return none ? "" : defName(d.def, d.id);
    switch (d.def) {
        case "item": {
            const i = none ? null : itemData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(i?.commands ?? [])];
                case "stackable":
                case "members":
                case "wearable":
                    return i?.[name] ?? false;
                case "value":
                case "heals":
                case "wieldLevel":
                    return i?.[name] ?? NaN;
                case "wieldSkill":
                    return i?.wieldSkill ?? "";
            }
            break;
        }
        case "npc": {
            const n = none ? null : npcData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(n?.commands ?? [])];
                case "combatLevel":
                case "maxHit":
                case "attack":
                case "strength":
                case "defense":
                case "hits":
                    return n?.[name] ?? NaN;
            }
            break;
        }
        case "scenery": {
            const s = none ? null : sceneryData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(s?.commands ?? [])];
                case "width":
                case "height":
                    return s?.[name] ?? NaN;
                case "level":
                    return s?.gathers[0]?.level ?? NaN;
                case "gives":
                    return defs(s?.gathers[0]?.gives ?? []);
                case "level2":
                    return s?.gathers[1]?.level ?? NaN;
                case "gives2":
                    return defs(s?.gathers[1]?.gives ?? []);
            }
            break;
        }
        case "wall":
            if (name === "commands") return none ? [] : [...wallData(d.id, realm).commands];
            break;
        case "prayer":
            if (name === "level") return none ? NaN : PRAYER_LEVELS[d.id];
            break;
        case "spell":
            if (name === "level") return none ? NaN : spellData(d.id).level;
            break;
    }
    throw new Error(`a ${d.def} def's ${name}`);
}

/**
 * The def of the kind with the id, or the one named `key` of either realm's, as the compiler settles a name written
 * out; undefined when there is none, and why when there is more than one. A def the realm running lacks stops the bot
 * where it is used, naming it.
 */
export function lookup(kind: DefKind, by: "id" | "name", key: Value): Def | undefined | string {
    if (by === "id") {
        const id = number(key);
        return Number.isInteger(id) && id >= 0 && id < defCount(kind) ? defValue(kind, id) : undefined;
    }
    const name = text(key);
    const ids = named(kind, name);
    if (ids.length === 0) return undefined;
    if (ids.length > 1)
        return `${ids.length} ${kind}s are named ${JSON.stringify(name)}: name one by its id, ${ids.join(", ")}.`;
    return defValue(kind, ids[0]);
}

const handle = (r: Ref): Handle => ({handle: r.kind, of: r});

/** The combat styles, by the number the client sends. */
export const COMBAT_STYLES = ["Controlled", "Aggressive", "Accurate", "Defensive"];

/** What a command's argument refers to: something seen, or a slot. */
function refOf(v: Value, kinds: Ref["kind"][]): Ref | null {
    if (typeof v !== "object" || v === null || Array.isArray(v) || !("handle" in v) || !isRef(v.of)) return null;
    return kinds.includes(v.of.kind) && v.of.id >= 0 ? v.of : null;
}

/** A def argument's id, of the kind; -1 for anything else. */
const defId = (v: Value, kind: DefKind) => (isDef(v) && v.def === kind ? v.id : -1);

/** A comparison as the view tests it. */
const OPS: Record<CompareOp, NumOp> = {"<": "<", "<=": "≤", "==": "=", "!=": "≠", ">=": "≥", ">": ">"};

/** The host of a script running on `realm`. */
export function hostOf(v: ClientView, realm: Realm): Host {
    /** The def of something seen or held. */
    const defOf = (r: Ref): Def => {
        const d = v.of(r, "def", null);
        return isDefRef(d) ? defValue(d.def, d.id) : defValue("item", -1);
    };
    /**
     * The command's slot of the target's def, 1 or 2: the first when none is named; a fault when its def has the command
     * on another realm only; a warning when on none.
     */
    const slotOf = (r: Ref, command: Value): 1 | 2 | {fault: string} | string => {
        if (command === undefined) return 1;
        const d = defOf(r);
        const cs = defFact(d, "commands", realm) as string[];
        const i = cs.indexOf(text(command));
        if (i >= 0) return i === 0 ? 1 : 2;
        const other: Realm = realm === "radium" ? "kimchi" : "radium";
        if ((defFact(d, "commands", other) as string[]).includes(text(command)))
            return {fault: onlyOn(`${defName(d.def, d.id)}'s ${JSON.stringify(text(command))}`, other)};
        return `${defName(d.def, d.id)} has no ${JSON.stringify(text(command))}`;
    };
    /** A command's packet, or why it cannot be sent: its target is not there; or a fault. */
    const packet = (fn: string, a: Value[]): Packet | string | {fault: string} => {
        const target = (kinds: Ref["kind"][], what: string, i = 0) => {
            const r = refOf(a[i], kinds);
            if (!r) return `no ${what}`;
            if (v.of(r, "present", null) === true) return r;
            return r.kind === "slot" || r.kind === "worn" ? `no such item` : `the ${what} is gone`;
        };
        const on = <P extends Packet>(r: Ref | string, make: (r: Ref) => P): P | string =>
            typeof r === "string" ? r : make(r);
        switch (fn) {
            case "walk": {
                let tiles: {x: number; y: number}[];
                if (a.length >= 2) tiles = [{x: number(a[0]), y: number(a[1])}];
                else {
                    const list = a[0];
                    if (!Array.isArray(list)) return "no tiles";
                    tiles = [];
                    for (const t of list) {
                        const r = refOf(t, ["tile", "scenery", "wall", "npc", "player", "ground"]);
                        if (!r || v.of(r, "present", null) !== true) return "a tile of the walk is gone";
                        tiles.push({x: Number(v.of(r, "x", null)), y: Number(v.of(r, "y", null))});
                    }
                }
                const w = waypoints(tiles);
                return typeof w === "string" ? w : {k: "walk", tiles: w};
            }
            case "interact": {
                const r = target(["scenery", "wall", "npc"], "target");
                if (typeof r === "string") return r;
                const op = slotOf(r, a[1]);
                return typeof op === "number" ? {k: "interact", ref: r, op} : op;
            }
            case "talkTo":
                return on(target(["npc"], "NPC"), (ref) => ({k: "talkTo", ref}));
            case "attack":
                return on(target(["npc"], "NPC"), (ref) => ({k: "attack", ref}));
            case "take":
                return on(target(["ground"], "ground item"), (ref) => ({k: "take", ref}));
            case "itemCommand": {
                const r = target(["slot", "worn"], "item");
                if (typeof r === "string") return r;
                const d = defOf(r);
                const cs = defFact(d, "commands", realm) as string[];
                if (cs.length === 0) return `${defName(d.def, d.id)} has no command`;
                const i = a[1] === undefined ? 0 : cs.indexOf(text(a[1]));
                if (i < 0) return `${defName(d.def, d.id)} has no ${JSON.stringify(text(a[1]))}`;
                return r.kind === "worn"
                    ? {k: "wornCommand", slot: r.id, command: i}
                    : {k: "itemCommand", slot: r.id, command: i};
            }
            case "unequip":
                return on(target(["slot", "worn"], "item"), (ref) =>
                    ref.kind === "worn" ? {k: "remove", slot: ref.id} : {k: "unequip", slot: ref.id},
                );
            case "drop":
                return on(target(["slot", "worn"], "item"), (ref) =>
                    ref.kind === "worn" ? {k: "dropWorn", slot: ref.id} : {k: "drop", slot: ref.id},
                );
            case "equip":
                return on(target(["slot"], "item"), (ref) => ({k: "equip", slot: ref.id}));
            case "depositWorn":
                if (a.length === 0) return {k: "depositWorn", slot: null};
                return on(target(["worn"], "worn item"), (ref) => ({k: "depositWorn", slot: ref.id}));
            case "equipFromBank": {
                const item = defId(a[0], "item");
                return item < 0 ? "no item" : {k: "equipFromBank", item};
            }
            case "answer": {
                if (typeof a[0] === "number") return {k: "answer", option: a[0]};
                const menu = v.me("menu", null);
                const option = Array.isArray(menu)
                    ? menu.findIndex((o) => typeof o === "string" && o.includes(text(a[0])))
                    : -1;
                return option < 0 ? `no ${JSON.stringify(text(a[0]))} in the menu` : {k: "answer", option};
            }
            case "answerSleep": {
                const word = v.me("sleepWord", null);
                return typeof word === "string" && word !== "" ? {k: "sleepWord", word} : "no sleep screen";
            }
            case "withdraw":
            case "deposit": {
                const item = defId(a[0], "item");
                return item < 0 ? "no item" : {k: fn, item, amount: number(a[1])};
            }
            case "buy":
            case "sell": {
                const item = defId(a[0], "item");
                return item < 0 ? "no item" : {k: fn, item};
            }
            case "closeBank":
            case "closeShop":
            case "logout":
            case "idle":
                return {k: fn};
            case "stop":
                return {k: "stop", why: text(a[0])};
            case "use": {
                const item = target(["slot", "worn"], "item");
                if (typeof item === "string") return item;
                if (item.kind === "worn")
                    return on(target(["wall"], "wall", 1), (r) => ({k: "useWorn", slot: item.id, on: r}));
                return on(target(["slot", "ground", "scenery", "wall", "npc", "player"], "target", 1), (r) => ({
                    k: "use",
                    slot: item.id,
                    on: r,
                }));
            }
            case "cast": {
                const spell = defId(a[0], "spell");
                if (spell < 0) return "no spell";
                if (a.length < 2) return {k: "cast", spell, on: null};
                return on(target(["npc", "player", "slot", "ground", "scenery"], "target", 1), (r) => ({
                    k: "cast",
                    spell,
                    on: r,
                }));
            }
            case "prayerOn":
            case "prayerOff": {
                const prayer = defId(a[0], "prayer");
                return prayer < 0 ? "no prayer" : {k: "prayer", prayer, on: fn === "prayerOn"};
            }
            case "setCombatStyle": {
                const style = COMBAT_STYLES.indexOf(text(a[0]));
                return style < 0 ? "no such style" : {k: "combatStyle", style};
            }
            default:
                throw new Error(`command ${fn}`);
        }
    };

    const command = (fn: string, a: Value[]) => {
        const p = packet(fn, a);
        if (typeof p === "string") return {warn: p};
        if ("fault" in p) return p;
        // The trace's words are no part of what the command reads: its target's place in them changes no packet.
        const words = () => describe(p, v, realm);
        return {packet: p, why: p.k === "idle" ? "idle" : v.quiet ? v.quiet(words) : words()};
    };

    return {
        meter: (m) => v.meter?.(m),
        ...(v.watched && v.version ? {watched: v.watched, version: v.version} : {}),
        bot: (name, args) => value(v.me(name, args)),
        member: (on, name, args) => {
            if (!isRef(on.of)) throw new Error(`a ${on.handle}'s ${name}`);
            return value(v.of(on.of, name, args));
        },
        command,
        def: (d, name) => defFact(d, name, realm),
        lookup: (kind, by, key) => lookup(kind, by, key),
        lacks: (x) => {
            if (isDef(x)) return has(realm, x.def, x.id) || x.id < 0 ? null : onlyOn(defName(x.def, x.id), "kimchi");
            const skill = KIMCHI_SKILLS.find((s) => s === x);
            return skill !== undefined && realm !== "kimchi" ? onlyOn(skill, "kimchi") : null;
        },
        compare: (on, name, args, op, rhs) => {
            const r = on ? on.of : null;
            if (r !== null && !isRef(r)) return null;
            return v.test(r, name, args.length ? args : null, OPS[op], rhs);
        },
        tested: (t, holds) => {
            if (t === null || v.tested === undefined) return false;
            const operand = (o: Operand): ViewOperand | null => {
                const r = o.on ? o.on.of : null;
                return r !== null && !isRef(r) ? null : {ref: r, name: o.name, args: o.args, lin: o.lin};
            };
            const a = operand(t.a);
            if (a === null) return false;
            if (t.k === "truthy") return v.tested({k: "truthy", a}, holds);
            const b = typeof t.b === "number" ? t.b : operand(t.b);
            return b !== null && v.tested({k: "compare", a, op: OPS[t.op], b}, holds);
        },
        shown: (x) => {
            if (isDef(x)) return defFact(x, "name", realm) as string;
            if (typeof x !== "object" || x === null || Array.isArray(x) || !("handle" in x) || !isRef(x.of))
                return null;
            const r = x.of;
            const words = () => {
                if (x.handle === "player") {
                    const name = v.of(r, "name", null);
                    return typeof name === "string" ? name : null;
                }
                const d = value(v.of(r, "def", null));
                return isDef(d) ? (defFact(d, "name", realm) as string) : null;
            };
            return v.quiet ? v.quiet(words) : words();
        },
    };
}

/** A packet as the trace names it. */
function describe(p: Packet, v: ClientView, realm: Realm): string {
    const text = (f: Fact) => (typeof f === "string" || typeof f === "number" ? String(f) : "");
    const defOf = (r: Ref) => {
        if (r.kind === "player") return null;
        const d = v.of(r, "def", null);
        return isDefRef(d) && d.id >= 0 ? d : null;
    };
    const name = (r: Ref) => {
        const d = defOf(r);
        return d ? defName(d.def, d.id) : text(v.of(r, "name", null));
    };
    const where = (r: Ref) =>
        r.kind === "slot" ? name(r) : `${name(r)} (${text(v.of(r, "x", null))}, ${text(v.of(r, "y", null))})`;
    const itemName = (id: number) => defName("item", id);
    switch (p.k) {
        case "walk": {
            const last = p.tiles[p.tiles.length - 1];
            return p.tiles.length === 1
                ? `to (${last.x}, ${last.y})`
                : `to (${last.x}, ${last.y}) by ${p.tiles.length} tiles`;
        }
        case "interact": {
            const d = defOf(p.ref);
            const cs = d ? (defFact(defValue(d.def, d.id), "commands", realm) as string[]) : [];
            return `${cs[p.op - 1] ?? ""} ${where(p.ref)}`;
        }
        case "talkTo":
        case "attack":
        case "take":
            return where(p.ref);
        case "itemCommand":
        case "wornCommand": {
            const r: Ref = {kind: p.k === "itemCommand" ? "slot" : "worn", id: p.slot};
            const d = defOf(r);
            const cs = d ? (defFact(defValue(d.def, d.id), "commands", realm) as string[]) : [];
            return `${cs[p.command] ?? ""} ${name(r)}`;
        }
        case "equip":
        case "unequip":
        case "drop":
            return name({kind: "slot", id: p.slot});
        case "remove":
        case "dropWorn":
            return name({kind: "worn", id: p.slot});
        case "depositWorn":
            return p.slot === null ? "everything worn" : name({kind: "worn", id: p.slot});
        case "equipFromBank":
            return itemName(p.item);
        case "use":
            return `${name({kind: "slot", id: p.slot})} with ${where(p.on)}`;
        case "useWorn":
            return `${name({kind: "worn", id: p.slot})} with ${where(p.on)}`;
        case "cast": {
            const spell = defName("spell", p.spell);
            return p.on ? `${spell} on ${where(p.on)}` : spell;
        }
        case "prayer":
            return defName("prayer", p.prayer);
        case "combatStyle":
            return COMBAT_STYLES[p.style];
        case "answer":
            return `option ${p.option}`;
        case "sleepWord":
            return p.word;
        case "withdraw":
        case "deposit":
            return `${p.amount} ${itemName(p.item)}`;
        case "buy":
        case "sell":
            return itemName(p.item);
        case "stop":
            return p.why;
        default:
            return "";
    }
}
