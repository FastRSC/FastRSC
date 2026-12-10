/**
 * The view packets of 69 to 204 (the server's `rev203.ViewGenerator` under each family's layout): the layout's opcodes
 * and widths, 5-bit mob offsets and an added player's known bit, scenery without its direction, no boundaries'
 * removals, an appearance named by its username hash, and chat in the family's code after its length.
 */

import type {Bytes} from "./bytes.ts";
import {hashName, readChat} from "./chat.ts";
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
    tail,
} from "./places.ts";
import {OP, type OwnView} from "./view.ts";

export function decodeAuthentic(v: OwnView, opcode: number, r: Bytes): boolean {
    const ops = v.layout.opcodes;
    switch (opcode) {
        case ops[OP.playerCoords]:
            playerCoords(v, r, 5, true);
            return true;
        case ops[OP.npcCoords]:
            npcCoords(v, r, 5);
            return true;
        case ops[OP.updatePlayers]:
            playerUpdates(v, r, (rr) => hashName(skipAppearanceId(rr).u64()));
            return true;
        case ops[OP.updateNpc]:
            npcUpdates(v, r);
            return true;
        case ops[OP.scenery]:
            scenery(v, r, false);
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

function skipAppearanceId(r: Bytes): Bytes {
    r.u16();
    return r;
}

/**
 * Player updates as 69 to 235 pack them: a bubble, chat (type 6 a player's side of a dialogue), damage, a projectile at
 * an NPC (3) or a player (4), an appearance whose head `name` reads; 235's public chat has its icon first.
 */
export function playerUpdates(v: OwnView, r: Bytes, name: (r: Bytes) => string, icon = false): void {
    const code = v.layout.playerChat;
    for (let n = r.u16(); n > 0; n--) {
        const index = r.u16();
        const type = r.u8();
        switch (type) {
            case 0:
                v.bubble(index, r.u16());
                break;
            case 1:
                if (icon) r.u8();
                v.chat(false, index, readChat(r, code));
                break;
            case 6:
                v.chat(false, index, readChat(r, code), "quest");
                break;
            case 2:
                damage(v, false, index, r);
                break;
            case 3:
            case 4:
                shot(v, false, index, type, r);
                break;
            case 5:
                v.look(index, tail(r, name(r), false));
                break;
            default:
                throw new Error(`a player update of type ${type}`);
        }
    }
}

/** NPC updates as 69 to 235 pack them: chat after whom it speaks to, in the layout's NPC code, and damage. */
export function npcUpdates(v: OwnView, r: Bytes): void {
    const code = v.layout.npcChat;
    for (let n = r.u16(); n > 0; n--) {
        const index = r.u16();
        const type = r.u8();
        if (type === 1) {
            const to = recipient(r);
            v.chat(true, index, readChat(r, code), "public", to);
        } else if (type === 2) {
            damage(v, true, index, r);
        } else {
            throw new Error(`an NPC update of type ${type}`);
        }
    }
}
