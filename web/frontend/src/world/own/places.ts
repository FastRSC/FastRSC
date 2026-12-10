/**
 * The packets every view encoding packs alike but for a few widths and bytes (the server's `ViewUpdater` and each
 * family's `ViewGenerator`): the players' and NPCs' lists of 69 and up, and the ground items, scenery, boundaries and
 * location clears of all, each tile an offset from where the client stands.
 */

import {Bits, type Bytes} from "./bytes.ts";
import {type Look, OwnView} from "./view.ts";

/** The players' list: the client's own tile and sprite, its known players' changes, then those added. */
export function playerCoords(v: OwnView, r: Bytes, offsetBits: number, knownBit: boolean): void {
    const bits = new Bits(r);
    const xBits = v.layout.ownXBits;
    v.self = {index: v.self.index, x: bits.read(xBits), y: bits.read(xBits + 2), sprite: bits.read(4)};
    const players = v.known(bits, v.players);
    const entry = 11 + 2 * offsetBits + 4 + (knownBit ? 1 : 0);
    while (bits.left() >= entry) {
        const index = bits.read(11);
        const dx = OwnView.offset(bits.read(offsetBits), offsetBits);
        const dy = OwnView.offset(bits.read(offsetBits), offsetBits);
        const sprite = bits.read(4);
        if (knownBit) bits.read(1);
        players.push({index, x: v.self.x + dx, y: v.self.y + dy, sprite});
    }
    v.players = players;
}

/** The NPCs' list: the client's known NPCs' changes, then those added with their ids. */
export function npcCoords(v: OwnView, r: Bytes, offsetBits: number): void {
    const bits = new Bits(r);
    const npcs = v.known(bits, v.npcs) as typeof v.npcs;
    const {npcIndexBits, npcIdBits} = v.layout;
    const entry = npcIndexBits + 2 * offsetBits + 4 + npcIdBits;
    while (bits.left() >= entry) {
        const index = bits.read(npcIndexBits);
        const dx = OwnView.offset(bits.read(offsetBits), offsetBits);
        const dy = OwnView.offset(bits.read(offsetBits), offsetBits);
        const sprite = bits.read(4);
        npcs.push({index, x: v.self.x + dx, y: v.self.y + dy, sprite, id: bits.read(npcIdBits)});
    }
    v.npcs = npcs;
}

/**
 * Ground items: an id with 32768 added for one taken, a 255 for the items of a cell out of range; the custom client's
 * noted byte.
 */
export function groundItems(v: OwnView, r: Bytes): void {
    while (r.left() > 0) {
        if (r.peek() === 255) {
            r.u8();
            const x = v.self.x + r.s8();
            const y = v.self.y + r.s8();
            if (v.notes) r.u8();
            v.itemsCleared(x, y);
            continue;
        }
        const id = r.u16();
        const x = v.self.x + r.s8();
        const y = v.self.y + r.s8();
        const noted = v.notes ? r.u8() !== 0 : false;
        if (id >= 32768) v.itemRemoved(x, y, id - 32768);
        else v.itemAdded(x, y, id, noted);
    }
}

/** Scenery: an id at a tile, 60000 for none; the custom client is sent its direction. */
export function scenery(v: OwnView, r: Bytes, withDirection: boolean): void {
    while (r.left() > 0) {
        const id = r.u16();
        const x = v.self.x + r.s8();
        const y = v.self.y + r.s8();
        v.sceneryAt(x, y, id, withDirection ? r.u8() : null);
    }
}

/** Boundaries: an id at a tile and direction, 60000 for none (the custom client's alone). */
export function boundaries(v: OwnView, r: Bytes): void {
    while (r.left() > 0) {
        const id = r.u16();
        const x = v.self.x + r.s8();
        const y = v.self.y + r.s8();
        v.boundaryAt(x, y, id, r.u8());
    }
}

/** Location clears: each tile's cell emptied of what rests there. */
export function clearLocations(v: OwnView, r: Bytes): void {
    while (r.left() > 0) {
        const x = v.self.x + r.s16();
        const y = v.self.y + r.s16();
        v.cleared(x, y);
    }
}

/** A projectile update (3 at an NPC, 4 at a player): its sprite, then the victim's index. */
export function shot(v: OwnView, fromNpc: boolean, from: number, type: number, r: Bytes): void {
    const sprite = r.u16();
    v.shot(fromNpc, from, type === 3, r.u16(), sprite);
}

/** Whom an NPC's line is to: a player's index, -1 (65535 on the wire) for none. */
export function recipient(r: Bytes): number {
    const to = r.u16();
    return to === 65535 ? -1 : to;
}

/** A damage entry's amount, hits and max hits. */
export function damage(v: OwnView, npc: boolean, index: number, r: Bytes): void {
    v.damage(npc, index, r.u8(), r.u8(), r.u8());
}

/** An appearance's tail as 69 to 235 pack it: the sprites, the colours, the combat level and the skull. */
export function tail(r: Bytes, name: string, pkMode: boolean): Look {
    const sprites: number[] = [];
    for (let n = r.u8(); n > 0; n--) sprites.push(r.u8());
    const colours: [number, number, number, number] = [r.u8(), r.u8(), r.u8(), r.u8()];
    if (pkMode) r.u8();
    const combat = r.u8();
    const skulled = r.u8() !== 0;
    return {name, combat, skulled, sprites, colours};
}
