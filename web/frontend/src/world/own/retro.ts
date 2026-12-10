/**
 * 38's view packets (the server's `rev38.ViewGenerator`): every player and NPC shown sent whole each tick, three bytes
 * each and an NPC's id byte after; the players dropped from the view cleared by index, their looks with them; the
 * appearances in a packet of their own, each named by its username hash; chat as its length and text. The rest is 69's.
 */

import type {Bytes} from "./bytes.ts";
import {hashName} from "./chat.ts";
import {npcUpdates} from "./authentic.ts";
import {boundaries, clearLocations, damage, groundItems, scenery, shot, tail} from "./places.ts";
import {type Mob, OP, OwnView} from "./view.ts";

const TEXT = new TextDecoder();

/** A mob's index, offsets and sprite in three bytes. */
function position(v: OwnView, r: Bytes): Mob {
    const s = r.u16();
    const b = r.u8();
    const dx = OwnView.offset((s >> 1) & 31, 5);
    const dy = OwnView.offset(((s & 1) << 4) | (b >> 4), 5);
    return {index: s >> 6, x: v.self.x + dx, y: v.self.y + dy, sprite: b & 15};
}

export function decodeRetro(v: OwnView, opcode: number, r: Bytes): boolean {
    const ops = v.layout.opcodes;
    switch (opcode) {
        case ops[OP.playerCoords]: {
            v.self = {index: r.u16(), x: r.u16(), y: r.u16(), sprite: r.u8()};
            const players: Mob[] = [];
            while (r.left() >= 3) players.push(position(v, r));
            v.players = players;
            return true;
        }
        case ops[OP.npcCoords]: {
            const npcs = [];
            while (r.left() >= 4) npcs.push({...position(v, r), id: r.u8()});
            v.npcs = npcs;
            return true;
        }
        case ops[OP.removePlayers]:
            while (r.left() >= 2) v.looks.delete(r.u16());
            return true;
        case ops[OP.removeNpcs]:
            r.skip(r.left());
            return true;
        case ops[OP.retroAppearances]:
            for (let n = r.u16(); n > 0; n--) {
                const index = r.u16();
                r.u16();
                v.look(index, tail(r, hashName(r.u64()), true));
            }
            return true;
        case ops[OP.updatePlayers]:
            playerUpdates(v, r);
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

const QUEST = "@que@";

function playerUpdates(v: OwnView, r: Bytes): void {
    for (let n = r.u16(); n > 0; n--) {
        const index = r.u16();
        const type = r.u8();
        switch (type) {
            case 0:
                v.bubble(index, r.u16());
                break;
            case 1: {
                const text = TEXT.decode(r.counted());
                const quest = text.startsWith(QUEST);
                v.chat(false, index, quest ? text.slice(QUEST.length) : text, quest ? "quest" : "public");
                break;
            }
            case 2:
                damage(v, false, index, r);
                break;
            case 3:
            case 4:
                shot(v, false, index, type, r);
                break;
            default:
                throw new Error(`a player update of type ${type}`);
        }
    }
}
