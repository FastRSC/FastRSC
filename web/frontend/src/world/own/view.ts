/**
 * What one character's game client holds (docs/2026-11-24-world-map.md §7.5), taken up from its stream's seed and kept
 * by its bytes each tick, in one shape whatever the family: itself, the players and NPCs in its view in its list's
 * order, the ground items, scenery and boundaries it was sent, and what each mob said, showed, fired or took this tick.
 * It is the character's client state, not the map's: each view encoding's decoder (custom.ts, authentic.ts, rev235.ts,
 * retro.ts) reads its packets into it, the map draws from it (ownWorld.ts), the panels' and screens' packets go to
 * {@link OwnView.client} (client.ts), and a packet nothing reads yet is kept by opcode in {@link OwnView.unread}.
 */

import {type Bits, Bytes} from "./bytes.ts";
import {
    applyClient,
    CHAT,
    type ClientState,
    emptyClient,
    type ItemLookup,
    pushShown,
    QUEST,
    type Shown,
} from "./client.ts";
import {packets} from "./frames.ts";
import {tileDirection} from "./landscape.ts";

/** The layout a stream reads by (the server's `Codecs.StreamLayout`). */
export interface Layout {
    framing: number;
    view: number;
    /** By {@link OP}: each packet's opcode, 255 for none. */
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
    teleBubble: 11,
} as const;

/** How many opcodes a layout names. */
export const OPCODES = 12;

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

/** A custom client's player's group and clan tag, which its appearance block also carries. */
export interface Rank {
    group: number;
    clanTag: string | null;
}

/** What a custom client's player chat carries besides the line: its crown, muted and on Tutorial Island. */
export interface ChatMeta {
    crown: number;
    muted: boolean;
    tutorial: boolean;
}

const PLAIN: ChatMeta = {crown: 0, muted: false, tutorial: false};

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
    /** A scenery's or boundary's direction: the custom client's as sent, an authentic client's its tile's. */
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

/**
 * A tick's line, as the client was sent it: a mob's index (a player's, or the client's NPC's), its text, null where
 * unread; a player's `public` chat or its side of a dialogue (`quest`); and whom an NPC speaks to, a player index, -1
 * none.
 */
export interface Line {
    npc: boolean;
    index: number;
    text: string | null;
    kind: "public" | "quest";
    to: number;
}

/** A projectile a mob fired this tick: each end's index as the client was sent it, and the sprite. */
export interface Shot {
    fromNpc: boolean;
    from: number;
    toNpc: boolean;
    to: number;
    sprite: number;
}

/** A teleport bubble the client was sent: at a tile, a telegrab's or a teleport's. */
export interface TeleportBubble {
    x: number;
    y: number;
    grab: boolean;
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

/** One more change counted for a thing's id; none for no thing. */
function changed(counts: Map<number, number>, id: number | undefined): void {
    if (id !== undefined) counts.set(id, (counts.get(id) ?? 0) + 1);
}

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
    /** By player index, the custom client's group and clan tag last sent. */
    readonly ranks = new Map<number, Rank>();
    items: Thing[] = [];
    /** By tile. */
    readonly scenery = new Map<number, Thing>();
    /** By tile and direction. */
    readonly boundaries = new Map<number, Thing>();
    /** Counts the changes to `scenery` and `boundaries`. */
    thingsChanged = 0;
    /** By a thing's id, counts the changes to `scenery` and to `boundaries` that put one of the id there or took one. */
    readonly sceneryChanged = new Map<number, number>();
    readonly boundariesChanged = new Map<number, number>();
    /** By player index, and by the client's NPC index. */
    readonly playerMarks = new Map<number, Marks>();
    readonly npcMarks = new Map<number, Marks>();
    /** The ticks taken since the seed. */
    tick = 0;
    /** The last tick's lines. */
    lines: Line[] = [];
    /** The last tick's projectiles. */
    shots: Shot[] = [];
    /** The last tick's teleport bubbles. */
    teleports: TeleportBubble[] = [];
    /** Each packet nothing reads yet, by opcode: its last payload, held for what will read it. */
    readonly unread = new Map<number, Uint8Array>();
    /** What the client holds for its panels and screens. */
    readonly client: ClientState = emptyClient();
    /** The family's opcode of each packet {@link client} reads, to the custom client's, as the seed maps them. */
    readonly stateOps = new Map<number, number>();
    /** Told each packet of a tick in order before it is read: what follows the client's own reading (play/clientWorld.ts). */
    onPacket: ((opcode: number, payload: Uint8Array) => void) | null = null;
    private itemDefs: ItemLookup | null = null;
    /** The client state's packets and lines while the item definitions are not yet at hand, in order. */
    private pending: ({op: number; payload: Uint8Array} | Shown)[] = [];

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
        this.shots = [];
        this.teleports = [];
        this.read(bytes, decoder);
    }

    /**
     * Bytes the world wrote between ticks, read as part of the last tick's view: no tick is taken, and its lines,
     * projectiles and bubbles are added to.
     */
    applyBetweenTicks(bytes: Uint8Array, decoder: Decoder): void {
        this.read(bytes, decoder);
    }

    private read(bytes: Uint8Array, decoder: Decoder): void {
        const bubble = this.layout.opcodes[OP.teleBubble];
        for (const p of packets(bytes, this.layout.framing)) {
            this.onPacket?.(p.opcode, p.payload);
            const r = new Bytes(p.payload);
            const op = this.stateOps.get(p.opcode);
            if (p.opcode === bubble && bubble !== 255) this.teleportBubble(r);
            else if (op !== undefined) this.clientPacket(op, p.payload);
            else if (!decoder(this, p.opcode, r)) this.unread.set(p.opcode, p.payload.slice());
        }
        if (!this.boundaryRemovals()) this.pruneBoundaries();
    }

    /** The realm's item definitions, which the client state's amounts are read by: its packets wait for them. */
    setItems(items: ItemLookup): void {
        this.itemDefs = items;
        const held = this.pending;
        this.pending = [];
        for (const p of held) {
            if ("op" in p) this.clientPacket(p.op, p.payload);
            else pushShown(this.client, p);
        }
    }

    /** A packet of the client state, `op` the custom client's opcode; throws on one it cannot read. */
    clientPacket(op: number, payload: Uint8Array): void {
        if (this.itemDefs === null || this.pending.length > 0) {
            this.pending.push({op, payload: payload.slice()});
            return;
        }
        const r = new Bytes(payload);
        applyClient(this.client, {family: this.family, notes: this.notes, items: this.itemDefs}, op, r);
    }

    /** A line the client shows, after the client state's packets before it. */
    private shown(s: Shown): void {
        if (this.itemDefs === null || this.pending.length > 0) this.pending.push(s);
        else pushShown(this.client, s);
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
        for (const [k, b] of this.boundaries) {
            if (!this.withinGrid(b.x, b.y)) {
                this.boundaries.delete(k);
                changed(this.boundariesChanged, b.id);
                this.thingsChanged++;
            }
        }
    }

    /** A teleport bubble: whether a telegrab's, then the tile as an offset from where the client stands now. */
    private teleportBubble(r: Bytes): void {
        const grab = r.u8() !== 0;
        this.teleports.push({grab, x: this.self.x + r.s8(), y: this.self.y + r.s8()});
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

    chat(npc: boolean, index: number, text: string | null, kind: Line["kind"] = "public", to = -1, meta = PLAIN): void {
        this.marks(npc, index).chat = {text, tick: this.tick};
        this.lines.push({npc, index, text, kind, to});
        if (text !== null) this.showLine(npc, index, text, kind, to, meta);
    }

    /**
     * The line as the client's chat box shows it: an NPC's to the character itself (PacketHandler.java:1894-1904), a
     * player's public line (:2646-2662), the character's own side of a dialogue (:2664-2673); none for a mob the client
     * does not hold.
     */
    private showLine(npc: boolean, index: number, text: string, kind: Line["kind"], to: number, meta: ChatMeta): void {
        if (npc) {
            const n = this.npcOf(index);
            if (n === undefined || to !== this.self.index) return;
            this.shown({type: QUEST, text, sender: null, colour: "@yel@", crown: 0, formerName: null, npc: n.id});
            return;
        }
        if (this.playerOf(index) === undefined) return;
        if (kind === "quest" && index !== this.self.index) return;
        const name = this.lookOf(index)?.name ?? null;
        const rank = this.ranks.get(index);
        const player = {
            group: rank?.group ?? null,
            clanTag: rank?.clanTag ?? null,
            muted: meta.muted,
            tutorial: meta.tutorial,
        };
        const quest = kind === "quest";
        this.shown({
            type: quest ? QUEST : CHAT,
            text,
            sender: name,
            colour: null,
            crown: quest ? 0 : meta.crown,
            formerName: name,
            player,
        });
    }

    rank(index: number, r: Rank): void {
        this.ranks.set(index, r);
        if (index === this.self.index && this.client.self !== null) {
            this.client.self = {...this.client.self, group: r.group, clanTag: r.clanTag};
        }
    }

    bubble(index: number, id: number): void {
        this.marks(false, index).bubble = {id, tick: this.tick};
    }

    shot(fromNpc: boolean, from: number, toNpc: boolean, to: number, sprite: number): void {
        this.shots.push({fromNpc, from, toNpc, to, sprite});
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
        if (index === this.self.index) {
            this.selfLook = l;
            const r = this.ranks.get(index);
            this.client.self = {name: l.name, group: r?.group ?? null, clanTag: r?.clanTag ?? null};
        }
    }

    /** Player `index`'s look, the self's included; null for none sent. */
    lookOf(index: number): Look | null {
        return index === this.self.index ? this.selfLook : (this.looks.get(index) ?? null);
    }

    /** The player of the client's list (or the client itself) of server index `index`. */
    playerOf(index: number): Mob | undefined {
        return index === this.self.index ? this.self : this.players.find((p) => p.index === index);
    }

    /** The NPC of the client's list of index `index`. */
    npcOf(index: number): Npc | undefined {
        return this.npcs.find((n) => n.index === index);
    }

    /** The scenery the client holds at the tile. */
    sceneryOn(x: number, y: number): Thing | undefined {
        return this.scenery.get(key(x, y));
    }

    /** A scenery sent: `dir` the custom client's, or null for one the client turns by its landscape's tile. */
    sceneryAt(x: number, y: number, id: number, dir: number | null): void {
        const k = key(x, y);
        this.thingsChanged++;
        changed(this.sceneryChanged, this.scenery.get(k)?.id);
        changed(this.sceneryChanged, id);
        if (id === 60000) this.scenery.delete(k);
        else this.scenery.set(k, {x, y, id, dir: dir ?? tileDirection(x, y)});
    }

    boundaryAt(x: number, y: number, id: number, dir: number): void {
        const k = key(x, y) * 4 + (dir & 3);
        this.thingsChanged++;
        changed(this.boundariesChanged, this.boundaries.get(k)?.id);
        changed(this.boundariesChanged, id);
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
        this.thingsChanged++;
        for (const [k, t] of this.scenery) {
            if (!out(t)) continue;
            this.scenery.delete(k);
            changed(this.sceneryChanged, t.id);
        }
        for (const [k, t] of this.boundaries) {
            if (!out(t)) continue;
            this.boundaries.delete(k);
            changed(this.boundariesChanged, t.id);
        }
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
