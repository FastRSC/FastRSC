/** An owner stream's seed (OWN kind 0, the server's `ViewSeed`), read into a {@link OwnView}: docs/2026-11-24-world-map.md §7.5. */

import {Bytes} from "./bytes.ts";
import type {ItemLookup} from "./client.ts";
import {packets} from "./frames.ts";
import {type Look, OPCODES, OwnView, VIEW_CUSTOM} from "./view.ts";

export const SEED_FORMAT = 3;

function look(r: Bytes): Look & {hits: number; max: number} {
    const name = r.str();
    const combat = r.u8();
    const skulled = r.u8() !== 0;
    const hits = r.u8();
    const max = r.u8();
    const sprites: number[] = [];
    for (let n = r.u8(); n > 0; n--) sprites.push(r.uv());
    const colours: [number, number, number, number] = [r.u8(), r.u8(), r.u8(), r.u8()];
    return {name, combat, skulled, sprites, colours, hits, max};
}

/**
 * The view a seed holds, its client state read by `items` (or held for {@link OwnView.setItems} without them); throws
 * on one that does not read.
 */
export function readSeed(b: Uint8Array, items: ItemLookup | null = null): OwnView {
    const r = new Bytes(b);
    const format = r.u8();
    if (format !== SEED_FORMAT) throw new Error(`a seed of format ${format}`);
    const version = r.uv();
    const family = r.u8();
    const viewDistance = r.u8();
    const notes = (r.u8() & 1) !== 0;
    const framing = r.u8();
    const view = r.u8();
    const opcodes: number[] = [];
    for (let i = 0; i < OPCODES; i++) opcodes.push(r.u8());
    const layout = {
        framing,
        view,
        opcodes,
        ownXBits: r.u8(),
        npcIndexBits: r.u8(),
        npcIdBits: r.u8(),
        playerChat: r.u8(),
        npcChat: r.u8(),
    };
    const self = {index: r.uv(), x: r.uv(), y: r.uv(), sprite: r.u8()};
    const v = new OwnView(version, family, viewDistance, notes, layout, self);
    const own = look(r);
    v.look(self.index, own);
    v.hits(self.index, own.hits, own.max);
    for (let n = r.uv(); n > 0; n--) {
        const index = r.uv();
        const p = {index, x: self.x + r.zz(), y: self.y + r.zz(), sprite: r.u8()};
        v.players.push(p);
        if (r.u8() !== 0) {
            const l = look(r);
            v.look(index, l);
            v.hits(index, l.hits, l.max);
        }
    }
    for (let n = r.uv(); n > 0; n--) {
        v.npcs.push({index: r.uv(), x: self.x + r.zz(), y: self.y + r.zz(), sprite: r.u8(), id: r.uv()});
    }
    for (let n = r.uv(); n > 0; n--) {
        const x = self.x + r.zz();
        const y = self.y + r.zz();
        const id = r.uv();
        v.itemAdded(x, y, id, r.u8() !== 0);
    }
    for (let n = r.uv(); n > 0; n--) {
        const x = self.x + r.zz();
        const y = self.y + r.zz();
        const id = r.uv();
        const dir = r.u8();
        // An authentic client turns a scenery by its landscape's tile, whichever way the server holds it.
        v.sceneryAt(x, y, id, view === VIEW_CUSTOM ? dir : null);
    }
    for (let n = r.uv(); n > 0; n--) {
        const x = self.x + r.zz();
        const y = self.y + r.zz();
        const id = r.uv();
        v.boundaryAt(x, y, id, r.u8());
    }
    for (let n = r.uv(); n > 0; n--) {
        const wire = r.u8();
        v.stateOps.set(wire, r.u8());
    }
    const state = r.take(r.uv());
    if (r.left() !== 0) throw new Error("bytes after the seed");
    if (items) v.setItems(items);
    // The state's packets are all the client state's but a frame a family sends before one (69's inventory size).
    for (const p of packets(state, framing)) {
        const op = v.stateOps.get(p.opcode);
        if (op !== undefined) v.clientPacket(op, p.payload);
    }
    return v;
}
