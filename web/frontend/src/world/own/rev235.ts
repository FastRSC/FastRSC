/**
 * 235's view packets (the server's `rev235.ViewGenerator`): the custom client's opcodes and widths but 5-bit mob offsets
 * with no known bit, scenery without its direction, no boundaries' removals, an appearance named twice in zero-quoted
 * strings, and chat in the prefix cipher, public chat after its icon.
 */

import type {Bytes} from "./bytes.ts";
import {npcUpdates, playerUpdates} from "./authentic.ts";
import {boundaries, clearLocations, groundItems, npcCoords, playerCoords, scenery} from "./places.ts";
import {OP, type OwnView} from "./view.ts";

export function decode235(v: OwnView, opcode: number, r: Bytes): boolean {
    const ops = v.layout.opcodes;
    switch (opcode) {
        case ops[OP.playerCoords]:
            playerCoords(v, r, 5, false);
            return true;
        case ops[OP.npcCoords]:
            npcCoords(v, r, 5);
            return true;
        case ops[OP.updatePlayers]:
            playerUpdates(
                v,
                r,
                (rr) => {
                    rr.u16();
                    const name = rr.zeroQuoted();
                    rr.zeroQuoted();
                    return name;
                },
                true,
            );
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
