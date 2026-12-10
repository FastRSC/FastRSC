/**
 * What one character's game client holds (docs/2026-11-24-world-map.md §7.5), taken up from its stream's seed and kept
 * by its bytes each tick: itself, the players and NPCs in its view in its list's order, the ground items, scenery and
 * boundaries it was sent, and what each mob said, showed or took this tick. Each view encoding's decoder (custom.ts,
 * authentic.ts, rev235.ts, retro.ts) reads its packets into it; any other packet is passed over by its length.
 */

import {type Bits, Bytes} from "./bytes.ts";
import {packets} from "./frames.ts";

/** The layout a stream reads by (the server's `Codecs.StreamLayout`). */
export interface Layout {
    framing: number;
    view: number;
    /** By {@link OP}: each view packet's opcode, 255 for none. */
    opcodes: number[];
    ownXBits: number;
    npcIndexBits: number;
    npcIdBits: number;
    playerChat: number;
    npcChat: number;
}

export const VIEW_CUSTOM = 0;
export const VIEW_AUTHENTIC = 1;
export const VIEW_235 = 2;
export const VIEW_RETRO = 3;

export const CHAT_LINE = 0;
export const CHAT_TEXT = 1;
export const CHAT_NIBBLES = 2;
export const CHAT_WORDS = 3;
export const CHAT_CIPHER = 4;

/** The places of {@link Layout.opcodes}. */
export const OP = {
    playerCoords: 0,
    npcCoords: 1,
    updatePlayers: 2,
    updateNpc: 3,
    scenery: 4,
    boundaries: 5,
    groundItems: 6,
    clearLocations: 7,
    removePlayers: 8,
    removeNpcs: 9,
    retroAppearances: 10,
} as const;

/** A player's look as its appearance block gave it. */
export interface Look {
    name: string;
    combat: number;
    skulled: boolean;
    /** The sprites as the family sends them: 38's are its own ids. */
    sprites: number[];
    /** Hair, top, trousers, skin. */
    colours: [number, number, number, number];
}

export interface Mob {
    /** A player's server index; an NPC's index as the client knows it. */
    index: number;
    x: number;
    y: number;
    sprite: number;
}

export interface Npc extends Mob {
    id: number;
}

export interface Thing {
    x: number;
    y: number;
    id: number;
    /** A scenery's direction, which only the custom client is sent; a boundary's always. */
    dir: number | null;
    noted?: boolean;
}

/** What a mob said, showed or took, and the tick of the view it came at. */
export interface Said {
    text: string | null;
    tick: number;
}

export interface Marks {
    chat?: Said;
    bubble?: {id: number; tick: number};
    hits?: {hits: number; max: number};
    damage?: {amount: number; tick: number};
}

/** A tick's lines, for the chat: a mob's index, a player's or the client's NPC's, and its text, null where unread. */
export interface Line {
    npc: boolean;
    index: number;
    text: string | null;
}

/** `dx`, `dy` of a step in each of a mob's walking sprites, 0 north (y less one) round clockwise. */
const STEPS: readonly (readonly [number, number])[] = [
    [0, -1],
    [1, -1],
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
    [-1, -1],
];

const key = (x: number, y: number) => x * 65536 + y;

/** A decoder of one view encoding: whether it read the packet as one of its own. */
export type Decoder = (v: OwnView, opcode: number, r: Bytes) => boolean;

export class OwnView {
    readonly version: number;
    readonly family: number;
    readonly viewDistance: number;
    /** A custom client's ground items carry a noted byte. */
    readonly notes: boolean;
    readonly layout: Layout;
    self: Mob;
    selfLook: Look | null;
    players: Mob[] = [];
    npcs: Npc[] = [];
    /** By player index, the look last sent. */
    readonly looks = new Map<number, Look>();
    items: Thing[] = [];
    /** By tile. */
    readonly scenery = new Map<number, Thing>();
    /** By tile and direction. */
    readonly boundaries = new Map<number, Thing>();
    /** By player index, and by the client's NPC index. */
    readonly playerMarks = new Map<number, Marks>();
    readonly npcMarks = new Map<number, Marks>();
    /** The ticks taken since the seed. */
    tick = 0;
    /** The last tick's lines. */
    lines: Line[] = [];

    constructor(version: number, family: number, viewDistance: number, notes: boolean, layout: Layout, self: Mob) {
        this.version = version;
        this.family = family;
        this.viewDistance = viewDistance;
        this.notes = notes;
        this.layout = layout;
        this.self = self;
        this.selfLook = null;
    }

    /** A tick's bytes, read by `decoder`; throws on bytes it cannot read, after which the view is not to be trusted. */
    apply(bytes: Uint8Array, decoder: Decoder): void {
        this.tick++;
        this.lines = [];
        for (const p of packets(bytes, this.layout.framing)) {
            decoder(this, p.opcode, new Bytes(p.payload));
        }
        if (!this.boundaryRemovals()) this.pruneBoundaries();
    }

    /** Whether the client is sent boundaries' removals: the custom client alone. */
    boundaryRemovals(): boolean {
        return this.layout.view === VIEW_CUSTOM;
    }

    /** The view distance's 8-tile cells round the client, as `withinGrid` tests them. */
    withinGrid(x: number, y: number): boolean {
        const dx = (this.self.x >> 3) - (x >> 3);
        const dy = (this.self.y >> 3) - (y >> 3);
        const r = this.viewDistance;
        return dx <= r && dx >= -r && dy <= r && dy >= -r;
    }

    /** A client sent no removals keeps the boundaries out of its grid's reach drawn no longer. */
    private pruneBoundaries(): void {
        for (const [k, b] of this.boundaries) if (!this.withinGrid(b.x, b.y)) this.boundaries.delete(k);
    }

    // ---- what the decoders do ----

    /** A mob of the list stepped in its walking direction `sprite`. */
    static step(m: Mob, sprite: number): void {
        const s = STEPS[sprite & 7];
        m.x += s[0];
        m.y += s[1];
        m.sprite = sprite;
    }

    marks(npc: boolean, index: number): Marks {
        const map = npc ? this.npcMarks : this.playerMarks;
        let m = map.get(index);
        if (!m) {
            m = {};
            map.set(index, m);
        }
        return m;
    }

    chat(npc: boolean, index: number, text: string | null): void {
        this.marks(npc, index).chat = {text, tick: this.tick};
        this.lines.push({npc, index, text});
    }

    bubble(index: number, id: number): void {
        this.marks(false, index).bubble = {id, tick: this.tick};
    }

    damage(npc: boolean, index: number, amount: number, hits: number, max: number): void {
        const m = this.marks(npc, index);
        m.damage = {amount, tick: this.tick};
        m.hits = {hits, max};
    }

    hits(index: number, hits: number, max: number): void {
        this.marks(false, index).hits = {hits, max};
    }

    look(index: number, l: Look): void {
        this.looks.set(index, l);
        if (index === this.self.index) this.selfLook = l;
    }

    /** Player `index`'s look, the self's included; null for none sent. */
    lookOf(index: number): Look | null {
        return index === this.self.index ? this.selfLook : (this.looks.get(index) ?? null);
    }

    /** The scenery the client holds at the tile. */
    sceneryOn(x: number, y: number): Thing | undefined {
        return this.scenery.get(key(x, y));
    }

    sceneryAt(x: number, y: number, id: number, dir: number | null): void {
        const k = key(x, y);
        if (id === 60000) this.scenery.delete(k);
        else this.scenery.set(k, {x, y, id, dir});
    }

    boundaryAt(x: number, y: number, id: number, dir: number): void {
        const k = key(x, y) * 4 + (dir & 3);
        if (id === 60000) this.boundaries.delete(k);
        else this.boundaries.set(k, {x, y, id, dir});
    }

    itemAdded(x: number, y: number, id: number, noted: boolean): void {
        this.items.push(this.notes ? {x, y, id, dir: null, noted} : {x, y, id, dir: null});
    }

    /** One item of `id` at the tile gone. */
    itemRemoved(x: number, y: number, id: number): void {
        const i = this.items.findIndex((t) => t.x === x && t.y === y && t.id === id);
        if (i >= 0) this.items.splice(i, 1);
    }

    /** The items in the 8-tile cell of the tile gone: what one item out of range clears. */
    itemsCleared(x: number, y: number): void {
        const cx = x >> 3;
        const cy = y >> 3;
        this.items = this.items.filter((t) => t.x >> 3 !== cx || t.y >> 3 !== cy);
    }

    /** Everything at rest in the 8-tile cell of the tile gone: a location clear. */
    cleared(x: number, y: number): void {
        const cx = x >> 3;
        const cy = y >> 3;
        const out = (t: Thing) => t.x >> 3 === cx && t.y >> 3 === cy;
        this.itemsCleared(x, y);
        for (const [k, t] of this.scenery) if (out(t)) this.scenery.delete(k);
        for (const [k, t] of this.boundaries) if (out(t)) this.boundaries.delete(k);
    }

    /**
     * The players' or NPCs' list packet's known part, as each family packs it: for each of the client's mobs, kept, a
     * step, a turn or gone. A player that moved is sent gone and then anew.
     */
    known(bits: Bits, list: Mob[]): Mob[] {
        const count = bits.read(8);
        const kept: Mob[] = [];
        for (let i = 0; i < count; i++) {
            const m = list.at(i);
            if (bits.read(1) === 0) {
                if (m) kept.push(m);
                continue;
            }
            if (bits.read(1) === 0) {
                const sprite = bits.read(3);
                if (m) {
                    OwnView.step(m, sprite);
                    kept.push(m);
                }
                continue;
            }
            const two = bits.read(2);
            if (two === 3) continue;
            const sprite = (two << 2) | bits.read(2);
            if (m) {
                m.sprite = sprite;
                kept.push(m);
            }
        }
        return kept;
    }

    /** A mob offset of `width` bits, as the client reads it: past half its range, negative. */
    static offset(v: number, width: number): number {
        const half = 1 << (width - 1);
        return v >= half ? v - 2 * half : v;
    }
}
