/**
 * The custom client's view packets (the server's `custom.ViewGenerator`): 6-bit mob offsets, scenery with its
 * direction, boundaries' removals, a ground item's noted byte on a bank-notes world, and player updates whose chat is
 * a line of text and whose appearance carries the name.
 */

import type {Bytes} from "./bytes.ts";
import {
    boundaries,
    clearLocations,
    damage,
    groundItems,
    npcCoords,
    playerCoords,
    recipient,
    scenery,
    shot,
} from "./places.ts";
import {OP, type OwnView} from "./view.ts";

export function decodeCustom(v: OwnView, opcode: number, r: Bytes): boolean {
    const ops = v.layout.opcodes;
    switch (opcode) {
        case ops[OP.playerCoords]:
            playerCoords(v, r, 6, false);
            return true;
        case ops[OP.npcCoords]:
            npcCoords(v, r, 6);
            return true;
        case ops[OP.updatePlayers]:
            playerUpdates(v, r);
            return true;
        case ops[OP.updateNpc]:
            npcUpdates(v, r);
            return true;
        case ops[OP.scenery]:
            scenery(v, r, true);
            return true;
        case ops[OP.boundaries]:
            boundaries(v, r);
            return true;
        case ops[OP.groundItems]:
            groundItems(v, r);
            return true;
        case ops[OP.clearLocations]:
            clearLocations(v, r);
            return true;
        default:
            return false;
    }
}

function playerUpdates(v: OwnView, r: Bytes): void {
    for (let n = r.u16(); n > 0; n--) {
        const index = r.u16();
        const type = r.u8();
        switch (type) {
            case 0:
                v.bubble(index, r.u16());
                break;
            case 1: {
                const crown = r.i32();
                v.chat(false, index, r.line(), "public", -1, {crown, muted: false, tutorial: false});
                break;
            }
            case 7: {
                const crown = r.i32();
                const muted = r.u8() > 0;
                const tutorial = r.u8() > 0;
                const text = r.line();
                v.chat(false, index, text === "" ? null : text, "public", -1, {crown, muted, tutorial});
                break;
            }
            case 6:
                v.chat(false, index, r.line(), "quest");
                break;
            case 2:
                damage(v, false, index, r);
                break;
            case 3:
            case 4:
                shot(v, false, index, type, r);
                break;
            case 5: {
                const name = r.line();
                const sprites: number[] = [];
                for (let k = r.u8(); k > 0; k--) sprites.push(r.u16());
                const colours: [number, number, number, number] = [r.u8(), r.u8(), r.u8(), r.u8()];
                const combat = r.u8();
                const skulled = r.u8() !== 0;
                const clanTag = r.u8() === 1 ? r.line() : null;
                r.skip(2);
                const group = r.s8();
                r.i32();
                v.rank(index, {group, clanTag});
                v.look(index, {name, combat, skulled, sprites, colours});
                break;
            }
            case 9:
                v.hits(index, r.u8(), r.u8());
                break;
            default:
                throw new Error(`a player update of type ${type}`);
        }
    }
}

function npcUpdates(v: OwnView, r: Bytes): void {
    for (let n = r.u16(); n > 0; n--) {
        const index = r.u16();
        const type = r.u8();
        switch (type) {
            case 1: {
                const to = recipient(r);
                v.chat(true, index, r.line(), "public", to);
                break;
            }
            case 2:
                damage(v, true, index, r);
                break;
            case 3:
            case 4:
                shot(v, true, index, type, r);
                break;
            default:
                throw new Error(`an NPC update of type ${type}`);
        }
    }
}
