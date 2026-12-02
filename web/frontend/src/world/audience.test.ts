import assert from "node:assert/strict";
import {test} from "node:test";
import type {Selection} from "@world3d/npcFocus.ts";
import {carriedSelection, selectedPlayerKey} from "./audience.ts";

const player = (serverIndex: number | null, name: string | null): Selection => ({
    thing: {kind: "player", name, npcId: null, serverIndex, inCombat: false},
});

void test("logging in carries a publicly selected player to staff's key", () => {
    const pub = player(81_234_567, null);
    assert.equal(selectedPlayerKey(pub), 81_234_567);
    const staff = carriedSelection(pub, 7);
    assert.equal(selectedPlayerKey(staff), 7);
});

void test("logging out carries the player to its public id, or to no one, and never its name", () => {
    const staff = player(7, "Kestrel");
    const shown = carriedSelection(staff, 81_234_567);
    assert.equal(selectedPlayerKey(shown), 81_234_567);
    assert.equal(shown?.thing?.name, null, "the public is not told the name");
    const hidden = carriedSelection(staff, null);
    assert.equal(selectedPlayerKey(hidden), null, "a player the public cannot see now is out of sight");
    assert.equal(hidden?.thing?.name, null);
});

void test("anything but a player is carried as it is", () => {
    const npc: Selection = {npc: {npc: 12}};
    assert.equal(carriedSelection(npc, 3), npc);
    assert.equal(carriedSelection(null, 3), null);
});
