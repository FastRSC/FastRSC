// A bot's view of a tick as the walker reads it (bot-lang-rs/walk's view.rs): the bot, what it holds and what it sees,
// as bytes. headless-bot-java's StepView writes the same bytes; bot-lang-rs/walk/tests/view-fixture.json holds views
// both are checked against.

/** The layout's version, the first byte. */
export const VERSION = 3;
/** A tick never seen. */
export const NONE = -1;
/** No index; as a u16 list count, a list never seen. */
export const NONE16 = 0xffff;

export const FLAG_FIGHTING = 1;
export const FLAG_MENU = 2;
/** A conversation is running (dialog.ts `Conversation.inDialog`). */
export const FLAG_DIALOG = 4;
export const FLAG_BANK = 8;
export const FLAG_HIT = 16;

export const ITEM_WORN = 1;
export const ITEM_NOTED = 2;

export const MOB_FIGHTING = 1;
export const MOB_SKULLED = 2;
/** The player is one of the host's own. */
export const MOB_OURS = 4;

/**
 * A view's bytes beside its lists' items: the version, tick, tile, flags, fight and walk sent (31), the lists' counts
 * (five u8, six u16), the conversation (9) and the last line's and last server line's ticks.
 */
const FIXED = 31 + 5 * 1 + 6 * 2 + 9 + 8;

const UTF8 = new TextEncoder();

function u8Of(v: number): number {
    if (!(Number.isInteger(v) && v >= 0 && v <= 0xff)) throw new RangeError(`${String(v)} for a u8`);
    return v;
}

function u16Of(v: number): number {
    if (!(Number.isInteger(v) && v >= 0 && v <= 0xffff)) throw new RangeError(`${String(v)} for a u16`);
    return v;
}

/** A u32, or a negative int as its two's complement, as a Java int is written (`NONE` is u32::MAX). */
function u32Of(v: number): number {
    if (!(Number.isInteger(v) && v >= -0x80000000 && v <= 0xffffffff)) throw new RangeError(`${String(v)} for a u32`);
    return v;
}

/** Little-endian bytes and the count of what they hold, kept between ticks. */
class Section {
    bytes = new Uint8Array(64);
    size = 0;
    count = 0;

    clear(): void {
        this.size = 0;
        this.count = 0;
    }

    private room(n: number): void {
        if (this.size + n > this.bytes.length) {
            const b = new Uint8Array(Math.max(this.bytes.length * 2, this.size + n));
            b.set(this.bytes.subarray(0, this.size));
            this.bytes = b;
        }
    }

    u8(v: number): this {
        u8Of(v);
        this.room(1);
        this.bytes[this.size++] = v;
        return this;
    }

    u16(v: number): this {
        u16Of(v);
        this.room(2);
        this.bytes[this.size++] = v;
        this.bytes[this.size++] = v >>> 8;
        return this;
    }

    u32(v: number): this {
        u32Of(v);
        this.room(4);
        for (let i = 0; i < 4; i++) this.bytes[this.size++] = v >>> (8 * i);
        return this;
    }

    /** A length (u16), then `s` as UTF-8, encoded in place. */
    text(s: string): void {
        this.room(2 + 3 * s.length);
        const {written} = UTF8.encodeInto(s, this.bytes.subarray(this.size + 2));
        if (written > 0xffff) throw new Error(`a text of ${String(written)} bytes`);
        this.bytes[this.size] = written;
        this.bytes[this.size + 1] = written >>> 8;
        this.size += 2 + written;
    }
}

function count8(s: Section): number {
    if (s.count > 0xff) throw new Error(`a list of ${String(s.count)} for a u8 count`);
    return s.count;
}

function count16(s: Section): number {
    if (s.count >= 0xffff) throw new Error(`a list of ${String(s.count)} for a u16 count`);
    return s.count;
}

/** Writes `v` little-endian, `n` bytes of it, at `at` of `out`; the byte after. */
function put(out: Uint8Array, at: number, v: number, n: number): number {
    for (let i = 0; i < n; i++) out[at + i] = v >>> (8 * i);
    return at + n;
}

function append(out: Uint8Array, at: number, s: Section): number {
    out.set(s.bytes.subarray(0, s.size), at);
    return at + s.size;
}

/**
 * A bot's view of a tick, filled in any order and taken as `bytes()`; `clear()` starts the next tick in the same room.
 * Coordinates are tiles, ticks the session's. A value outside its field's range throws a RangeError where it is
 * given, or for the tick, tile, flags, fight and walk sent, at `bytes()`; a list too long for its count throws at `bytes()`.
 */
export class StepView {
    private tickAt = 0;
    private x = 0;
    private y = 0;
    private flagBits = 0;
    private hitsThisFight = 0;
    private opponent = NONE16;
    private attackSent = NONE;
    private walkSent = NONE;
    private retreated = NONE;
    private walkWaypoints = 0;
    private walkEndX = 0;
    private walkEndY = 0;
    private menuNpc = NONE16;
    private menuOrdinal = 0;
    private talking = NONE16;
    private dialogAt = NONE;
    private lastLineAt = NONE;
    private lastServerLineAt = NONE;
    private seenBank = false;
    private readonly skills = new Section();
    private readonly inventory = new Section();
    private readonly wornItems = new Section();
    private readonly bank = new Section();
    private readonly npcs = new Section();
    private readonly players = new Section();
    private readonly boundaries = new Section();
    private readonly sceneries = new Section();
    private readonly grounds = new Section();
    private readonly menu = new Section();
    private readonly lines = new Section();
    private readonly lists = [
        this.skills,
        this.inventory,
        this.wornItems,
        this.bank,
        this.npcs,
        this.players,
        this.boundaries,
        this.sceneries,
        this.grounds,
        this.menu,
        this.lines,
    ];

    /** Every field back to a view of nothing, keeping the room its lists took. */
    clear(): this {
        this.tickAt = 0;
        this.x = 0;
        this.y = 0;
        this.flagBits = 0;
        this.hitsThisFight = 0;
        this.opponent = NONE16;
        this.attackSent = NONE;
        this.walkSent = NONE;
        this.retreated = NONE;
        this.walkWaypoints = 0;
        this.walkEndX = 0;
        this.walkEndY = 0;
        this.menuNpc = NONE16;
        this.menuOrdinal = 0;
        this.talking = NONE16;
        this.dialogAt = NONE;
        this.lastLineAt = NONE;
        this.lastServerLineAt = NONE;
        this.seenBank = false;
        for (const s of this.lists) s.clear();
        return this;
    }

    tick(tick: number): this {
        this.tickAt = tick;
        return this;
    }

    at(x: number, y: number): this {
        this.x = x;
        this.y = y;
        return this;
    }

    /** `FLAG_*` bits. */
    flags(flags: number): this {
        this.flagBits = flags;
        return this;
    }

    /**
     * The fight as the host sees it: hits the bot took in it, the NPC fought's server index (`NONE16` for none), and
     * the ticks the bot last sent an attack and a walk, and last walked out of a fight (`NONE` for never).
     */
    fight(hitsThisFight: number, opponent: number, attackSent: number, walkSent: number, retreated: number): this {
        this.hitsThisFight = hitsThisFight;
        this.opponent = opponent;
        this.attackSent = attackSent;
        this.walkSent = walkSent;
        this.retreated = retreated;
        return this;
    }

    /** The walk last sent: its waypoints' count (0 for none ever sent) and its last waypoint. */
    walk(waypoints: number, x: number, y: number): this {
        this.walkWaypoints = waypoints;
        this.walkEndX = x;
        this.walkEndY = y;
        return this;
    }

    skill(current: number, base: number): this {
        this.skills.count++;
        this.skills.u8(current).u8(base);
        return this;
    }

    /** An inventory slot, `ITEM_*` bits. */
    item(id: number, amount: number, bits: number): this {
        this.inventory.count++;
        this.inventory.u16(id).u32(amount).u8(bits);
        return this;
    }

    /** An item worn apart from the inventory, on a world with an equipment tab. */
    worn(slot: number, id: number, amount: number): this {
        this.wornItems.count++;
        this.wornItems.u8(slot).u16(id).u32(amount);
        return this;
    }

    /** An item of the bank as last seen open; a view with none has never seen it. */
    banked(id: number, amount: number): this {
        this.seenBank = true;
        this.bank.count++;
        this.bank.u16(id).u32(amount);
        return this;
    }

    /** The bank seen open, though empty. */
    bankSeen(): this {
        this.seenBank = true;
        return this;
    }

    /** An NPC in view, `MOB_*` bits. */
    npc(index: number, id: number, x: number, y: number, bits: number): this {
        this.npcs.count++;
        this.npcs.u16(index).u16(id).u16(x).u16(y).u8(bits);
        return this;
    }

    /** Another player in view, `MOB_*` bits. */
    player(index: number, x: number, y: number, bits: number): this {
        this.players.count++;
        this.players.u16(index).u16(x).u16(y).u8(bits);
        return this;
    }

    boundary(x: number, y: number, dir: number, id: number): this {
        this.boundaries.count++;
        this.boundaries.u16(x).u16(y).u8(dir).u16(id);
        return this;
    }

    scenery(x: number, y: number, id: number, dir: number): this {
        this.sceneries.count++;
        this.sceneries.u16(x).u16(y).u16(id).u8(dir);
        return this;
    }

    /** An item on the ground in view. */
    ground(x: number, y: number, id: number): this {
        this.grounds.count++;
        this.grounds.u16(x).u16(y).u16(id);
        return this;
    }

    /** An option of the open menu, in its order. */
    option(text: string): this {
        this.menu.count++;
        this.menu.text(text);
        return this;
    }

    /**
     * The conversation: the NPC whose menu is open (`NONE16` for none or a menu of no NPC's), the open menu's ordinal in
     * its conversation, from 0, the NPC last talking to the bot (`NONE16` for none), and the tick of the conversation's
     * last move (`NONE` for never).
     */
    dialog(menuNpc: number, menuOrdinal: number, talking: number, dialogAt: number): this {
        this.menuNpc = u16Of(menuNpc);
        this.menuOrdinal = u8Of(menuOrdinal);
        this.talking = u16Of(talking);
        this.dialogAt = u32Of(dialogAt);
        return this;
    }

    /** One of the lines shown this tick, in order: 1 for another player's, 0 for the server's own. */
    line(fromAPlayer: number, text: string): this {
        this.lines.count++;
        this.lines.u8(fromAPlayer);
        this.lines.text(text);
        return this;
    }

    /** The tick of the last line shown. */
    lastLine(tick: number): this {
        this.lastLineAt = tick;
        return this;
    }

    /** The tick of the last of the server's own lines. */
    lastServerLine(tick: number): this {
        this.lastServerLineAt = tick;
        return this;
    }

    /** The view as bytes, in an array of its own. */
    bytes(): Uint8Array {
        let size = FIXED;
        for (const s of this.lists) size += s.size;
        const out = new Uint8Array(size);
        out[0] = VERSION;
        let at = put(out, 1, u32Of(this.tickAt), 4);
        at = put(out, at, u16Of(this.x), 2);
        at = put(out, at, u16Of(this.y), 2);
        at = put(out, at, u8Of(this.flagBits), 1);
        at = put(out, at, u8Of(this.hitsThisFight), 1);
        at = put(out, at, u16Of(this.opponent), 2);
        at = put(out, at, u32Of(this.attackSent), 4);
        at = put(out, at, u32Of(this.walkSent), 4);
        at = put(out, at, u32Of(this.retreated), 4);
        at = put(out, at, u16Of(this.walkWaypoints), 2);
        at = put(out, at, u16Of(this.walkEndX), 2);
        at = put(out, at, u16Of(this.walkEndY), 2);
        at = append(out, put(out, at, count8(this.skills), 1), this.skills);
        at = append(out, put(out, at, count8(this.inventory), 1), this.inventory);
        at = append(out, put(out, at, count8(this.wornItems), 1), this.wornItems);
        at = append(out, put(out, at, this.seenBank ? count16(this.bank) : NONE16, 2), this.bank);
        at = append(out, put(out, at, count16(this.npcs), 2), this.npcs);
        at = append(out, put(out, at, count16(this.players), 2), this.players);
        at = append(out, put(out, at, count16(this.boundaries), 2), this.boundaries);
        at = append(out, put(out, at, count16(this.sceneries), 2), this.sceneries);
        at = append(out, put(out, at, count16(this.grounds), 2), this.grounds);
        at = append(out, put(out, at, count8(this.menu), 1), this.menu);
        at = put(out, at, this.menuNpc, 2);
        at = put(out, at, this.menuOrdinal, 1);
        at = put(out, at, this.talking, 2);
        at = put(out, at, this.dialogAt, 4);
        at = append(out, put(out, at, count8(this.lines), 1), this.lines);
        at = put(out, at, u32Of(this.lastLineAt), 4);
        put(out, at, u32Of(this.lastServerLineAt), 4);
        return out;
    }
}
