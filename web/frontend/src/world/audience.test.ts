import assert from "node:assert/strict";
import {test} from "node:test";
import type {Selection} from "@rsc-map-renderer/world3d/npcFocus.ts";
import {selectedPlayerKey} from "./audience.ts";

const player = (serverIndex: number | null, name: string | null): Selection => ({
    thing: {kind: "player", name, npcId: null, serverIndex, inCombat: false},
});

void test("a selected player is named by its key in the audience it was made in", () => {
    assert.equal(selectedPlayerKey(player(81_234_567, null)), 81_234_567);
    assert.equal(selectedPlayerKey(player(7, "Kestrel")), 7);
    assert.equal(selectedPlayerKey(player(null, null)), null);
});

void test("anything but a player names no player", () => {
    assert.equal(selectedPlayerKey({npc: {npc: 12}}), null);
    assert.equal(selectedPlayerKey(null), null);
});
