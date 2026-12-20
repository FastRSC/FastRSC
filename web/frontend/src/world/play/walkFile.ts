// The parts of a realm's walker file (api/nav/<realm>.walk, headless-bot-java rsc-map-renderer nav WalkFile.java, read
// by the walker's data.rs) that say how to take a crossing or make a bank stop, read in TypeScript: the transports'
// engagements, gates, kinds, costs and entries, the facts the gates read, the banks and what opens them, the gear the
// gates refuse, and the items a crossing or a gate reads by what they are. The map's planes are skipped, so it needs
// nothing of the walker itself.

import type {BankSpec, CrossingSpec, CrossingsFile, Engage} from "./crossings.ts";

/** A fact a transport's gate reads. */
export interface WalkFact {
    kindName: string;
    item: number;
    /** nav's Skill ordinal, -1 for none. */
    skill: number;
    threshold: number;
    /** The player cache's key it reads, "" for none. */
    key: string;
    /** Its truth for the walker's two probe accounts: one on foot with nothing, and one with nearly everything. */
    probe: readonly [boolean, boolean];
    /** Whether it refuses an item's notes as well as the item. */
    refusesNotes: boolean;
}

/** An engagement declared as data (EngageSpec): an action on a target, sent from `stand`, then its menus answered. */
export interface WalkEngage {
    target:
        | {k: "obj"; id: number; x: number; z: number; also: number[]}
        | {k: "wall"; id: number; x: number; z: number; dir: number}
        | {k: "npc"; spawns: number[]; ids: number[]}
        | {k: "self"};
    /** -1 for the best cutter where an item is used. */
    action:
        | {act: "click"; cmd: number}
        | {act: "npcCommand"; cmd: number}
        | {act: "use"; item: number}
        | {act: "cmd"; item: number}
        | {act: "cast"; spell: number};
    stand: "entry" | "reach" | "view";
    awaits: boolean;
    sequenced: boolean;
    dialog: string[][];
}

export interface WalkTransport {
    name: string;
    kind: string;
    /** Deci-ticks a use takes. */
    cost: number;
    /** Its gate: a postfix program over the file's facts (the walker's gate.rs). */
    gate: number[];
    /** Its gate's facts, as indices into the file's facts. */
    facts: number[];
    /** The teleport region it is cast from, -1 for a transport taken from its entries. */
    region: number;
    /** Each entry and the landing it leads to; none for a cast. */
    entries: {x: number; y: number; lx: number; ly: number}[];
    /** A cast's landing; null for a transport taken from its entries. */
    landing: {x: number; y: number} | null;
    /** How it is taken: declared, by a script of its own (`bespoke`, its name), or by its own code (null). */
    engage: WalkEngage | {bespoke: string} | null;
}

export interface WalkCrossings {
    /** The map's tiles a row, and rows, every floor's one under another. */
    width: number;
    height: number;
    facts: WalkFact[];
    transports: WalkTransport[];
    banks: BankSpec[];
    /** By a kind of fact that refuses carried gear, the items it refuses carried and those whose notes it refuses. */
    refusals: Map<string, {banned: number[]; noted: number[]}>;
    knife: number;
    meleeWeapons: number[];
    meals: number[];
}

const MAGIC = "RSCWALK9";
/** The reach planes, a mask and a loc mask: per tile, a byte each, after the steps'. */
const PLANES = 1 + 3 + 1 + 1;
/** A danger square's side, and its bytes per tile: base u8, ceiling and exposure u16. */
const SIDE = 64;
const DANGER_TILE = 5;
/** Gate opcodes that name a fact (gate.rs OP_FACT, OP_NOT_FACT), and those that name a count (OP_ALL, OP_ANY). */
const OP_FACT = 2;
const OP_NOT_FACT = 3;
const OP_ALL = 4;
const OP_ANY = 5;

class Reader {
    private at = 0;
    private readonly bytes: Uint8Array;
    private readonly view: DataView;
    private readonly text = new TextDecoder("utf-8", {fatal: true});

    constructor(bytes: Uint8Array) {
        this.bytes = bytes;
        this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    }

    private need(n: number): number {
        const at = this.at;
        if (n < 0 || at + n > this.bytes.length) throw new Error("not a walker file: truncated");
        this.at += n;
        return at;
    }
    skip(n: number): void {
        this.need(n);
    }
    u8(): number {
        return this.view.getUint8(this.need(1));
    }
    i32(): number {
        return this.view.getInt32(this.need(4));
    }
    count(): number {
        const n = this.i32();
        if (n < 0) throw new Error(`not a walker file: a count of ${String(n)}`);
        return n;
    }
    ints(n: number): number[] {
        return Array.from({length: n}, () => this.i32());
    }
    str(): string {
        const n = this.view.getUint16(this.need(2));
        return this.text.decode(this.bytes.subarray(this.need(n), this.at));
    }
    get done(): boolean {
        return this.at === this.bytes.length;
    }
}

/** The fact indices `gate` names. */
function gateFacts(gate: readonly number[]): number[] {
    const out: number[] = [];
    for (let pc = 0; pc < gate.length; pc++) {
        const op = gate[pc];
        if (op === OP_FACT || op === OP_NOT_FACT) {
            const f = gate[++pc];
            if (!out.includes(f)) out.push(f);
        } else if (op === OP_ALL || op === OP_ANY) pc++;
    }
    return out;
}

function engage(r: Reader, name: string): WalkTransport["engage"] {
    const kind = r.u8();
    if (kind === 0) return null;
    if (kind === 1) return {bespoke: r.str()};
    if (kind !== 2) throw new Error(`not a walker file: ${name}'s engagement of kind ${String(kind)}`);
    let target: WalkEngage["target"];
    const t = r.u8();
    if (t === 0) {
        const [id, x, z] = r.ints(3);
        target = {k: "obj", id, x, z, also: r.ints(r.u8())};
    } else if (t === 1) {
        const [id, x, z, dir] = r.ints(4);
        target = {k: "wall", id, x, z, dir};
    } else if (t === 2) {
        const spawns = r.ints(r.u8());
        target = {k: "npc", spawns, ids: r.ints(r.u8())};
    } else if (t === 3) target = {k: "self"};
    else throw new Error(`not a walker file: ${name}'s target of kind ${String(t)}`);
    let action: WalkEngage["action"];
    const a = r.u8();
    if (a === 0) action = {act: "click", cmd: r.u8()};
    else if (a === 1) action = {act: "npcCommand", cmd: r.u8()};
    else if (a === 2) action = {act: "use", item: r.i32()};
    else if (a === 3) action = {act: "cmd", item: r.i32()};
    else if (a === 4) action = {act: "cast", spell: r.i32()};
    else throw new Error(`not a walker file: ${name}'s action of kind ${String(a)}`);
    const s = r.u8();
    const stands = ["entry", "reach", "view"] as const;
    if (s >= stands.length) throw new Error(`not a walker file: ${name}'s stand ${String(s)}`);
    const stand = stands[s];
    const awaits = r.u8() !== 0;
    const sequenced = r.u8() !== 0;
    const dialog = Array.from({length: r.u8()}, () => Array.from({length: r.u8()}, () => r.str()));
    return {target, action, stand, awaits, sequenced, dialog};
}

/** The crossings' parts of the walker file `bytes`; throws on one that is not RSCWALK9 or that does not parse whole. */
export function readWalkCrossings(bytes: Uint8Array): WalkCrossings {
    const r = new Reader(bytes);
    const magic = new TextDecoder("latin1").decode(bytes.subarray(0, MAGIC.length));
    if (magic !== MAGIC) throw new Error(`not a walker file this page reads: headed "${magic}", not ${MAGIC}`);
    r.skip(MAGIC.length);
    const [width, height] = [r.count(), r.count()];
    r.skip(8);
    const tiles = width * height;
    r.skip(PLANES * tiles);
    r.skip(3 * r.count());
    r.skip(r.count());
    const facts = Array.from({length: r.count()}, (): WalkFact => {
        r.u8();
        const kindName = r.str();
        const [item, skill, threshold] = r.ints(3);
        const key = r.str();
        const probe = [r.u8() !== 0, r.u8() !== 0] as const;
        return {kindName, item, skill, threshold, key, probe, refusesNotes: r.u8() !== 0};
    });
    r.skip(r.count() * Math.ceil(tiles / 8));
    // The consumables: an item's id, or a charge's negative one with its item, uses key and charges an item.
    for (let n = r.count(); n > 0; n--) {
        if (r.i32() < 0) {
            r.skip(4);
            r.str();
            r.skip(4);
        }
    }
    const transports = Array.from({length: r.count()}, (): WalkTransport => {
        const name = r.str();
        const kind = r.str();
        const cost = r.i32();
        r.skip(4);
        const gate = r.ints(r.count());
        r.skip(2);
        // Its fare's clauses: a condition's program, then what it spends and how many.
        for (let n = r.u8(); n > 0; n--) r.skip(4 * r.count() + 8);
        r.skip(4 * 4 + 2 * 4);
        const region = r.i32();
        const [lx, ly] = r.ints(2);
        const entries = Array.from({length: r.count()}, () => {
            const [x, y, ex, ey] = r.ints(4);
            return {x, y, lx: ex, ly: ey};
        });
        const e = engage(r, name);
        // The pairs of items its gate wants worn that displace each other, which the walker narrows.
        r.skip(r.u8() * 2 * 4);
        const landing = region >= 0 ? {x: lx, y: ly} : null;
        return {name, kind, cost, gate, facts: gateFacts(gate), region, entries, landing, engage: e};
    });
    const banks = Array.from({length: r.count()}, (): BankSpec => {
        const [x, z, cx, cz] = r.ints(4);
        const quick = r.u8() !== 0;
        const staff = Array.from({length: r.u8()}, () => {
            const [index, id] = r.ints(2);
            return {index, id};
        });
        return {x, z, chest: cx < 0 ? null : [cx, cz], quick, staff};
    });
    const refusals = new Map<string, {banned: number[]; noted: number[]}>();
    for (let n = r.count(); n > 0; n--) {
        const kind = r.str();
        const banned = r.ints(r.count());
        refusals.set(kind, {banned, noted: r.ints(r.count())});
    }
    const knife = r.i32();
    const meleeWeapons = r.ints(r.count());
    const meals = r.ints(r.count());
    r.skip(4 * r.count());
    r.skip(r.count() * (8 + SIDE * SIDE * DANGER_TILE));
    if (!r.done) throw new Error("not a walker file: bytes past the danger");
    return {width, height, facts, transports, banks, refusals, knife, meleeWeapons, meals};
}

/**
 * The crossings as the page's walk reads them: of each transport declared as data, how it is taken, with the items its
 * gate wants worn; and of those that talk, take NPCs by id, use the best cutter or refuse notes, that.
 */
export function crossingsOf(w: WalkCrossings): CrossingsFile {
    const crossings: Record<string, CrossingSpec> = {};
    const engageBy: Record<string, Engage> = {};
    for (const t of w.transports) {
        const e = t.engage;
        if (e === null || "bespoke" in e) continue;
        const facts = t.facts.map((i) => w.facts[i]);
        const wears = facts.filter((f) => f.kindName === "WEARING").map((f) => f.item);
        const refusesNotes = facts.filter((f) => f.refusesNotes).map((f) => f.kindName);
        const target = e.target;
        const cutter = (e.action.act === "use" || e.action.act === "cmd") && e.action.item === -1;
        const npcIds = target.k === "npc" ? target.ids : [];
        // Only a crossing with something to say of it: the lab's walk reads a spec's presence as a menu to answer.
        if (e.awaits || e.dialog.length > 0 || npcIds.length > 0 || cutter || refusesNotes.length > 0) {
            crossings[t.name] = {
                awaits: e.awaits,
                dialog: e.dialog,
                sequenced: e.sequenced,
                npcIds,
                cutter,
                refusesNotes,
            };
        }
        engageBy[t.name] = {
            k: target.k,
            x: target.k === "obj" || target.k === "wall" ? target.x : -1,
            z: target.k === "obj" || target.k === "wall" ? target.z : -1,
            dir: target.k === "wall" ? target.dir : -1,
            ids: target.k === "obj" ? [target.id, ...target.also] : target.k === "wall" ? [target.id] : [],
            npcs: target.k === "npc" ? target.spawns : [],
            act: e.action.act,
            cmd: "cmd" in e.action ? e.action.cmd : -1,
            item: "item" in e.action ? e.action.item : -1,
            spell: "spell" in e.action ? e.action.spell : -1,
            wears,
        };
    }
    const noteBans: Record<string, number[]> = {};
    const banned: Record<string, number[]> = {};
    for (const [kind, r] of w.refusals) {
        noteBans[kind] = r.noted;
        banned[kind] = r.banned;
    }
    return {
        crossings,
        knife: w.knife,
        meleeWeapons: w.meleeWeapons,
        banks: w.banks,
        noteBans,
        engage: engageBy,
        banned,
        meals: w.meals,
    };
}
