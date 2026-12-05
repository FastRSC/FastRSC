import assert from "node:assert/strict";
import {test} from "node:test";
import {readThing, writeThing} from "./thingParam.ts";

void test("a still thing selected and followed comes back from its URL", () => {
    const things = [
        {kind: "object", name: "Ladder", npcId: 5, inCombat: false, dir: 2, at: {x: 139, z: 648}},
        {kind: "boundary", name: "Door", npcId: 2, inCombat: false, dir: 1, at: {x: 179, z: 488}},
        {kind: "item", name: "Bones", npcId: 20, inCombat: false, at: {x: 120, z: 3470}},
        {kind: "place", name: "Stow away", npcId: null, inCombat: false, at: {x: 339, z: 706}},
    ];
    for (const t of things) {
        const p = new URLSearchParams("world=1001&follow=1");
        writeThing(p, t);
        const back = readThing(new URLSearchParams(p.toString()));
        assert.equal(back?.kind, t.kind);
        assert.deepEqual(back.at, t.at);
        if (t.kind === "object" || t.kind === "boundary") {
            assert.equal(back.npcId, t.npcId);
            assert.equal(back.dir, t.dir);
        }
        assert.equal(p.get("follow"), "1");
    }
    const p = new URLSearchParams("thing=object:1,2,3,0");
    writeThing(p, {kind: "player", name: null, npcId: null, inCombat: false, serverIndex: 4});
    assert.equal(p.get("thing"), null, "a player is not a still thing");
    assert.equal(readThing(new URLSearchParams("thing=object:1,2")), null, "an object without its id");
});
