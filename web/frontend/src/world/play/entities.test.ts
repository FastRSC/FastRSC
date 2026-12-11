import assert from "node:assert/strict";
import {test} from "node:test";
import {AUTHENTIC_FLAGS} from "../stock/model.ts";
import {type EntitiesJson, entitiesFor} from "./entities.ts";

const npc = (name: string): EntitiesJson["npcs"][number] => [name, "", "", null, false, 0, 0, 0, 0];

/** A slice of the bake's shape: a banker at 0, Aubury at 54, Sedridor at 803. */
function json(): EntitiesJson {
    const npcs = Array.from({length: 804}, (_, i) => npc(`npc ${i}`));
    npcs[0] = ["Banker", "He can look after my money", "", null, false, 11, 8, 7, 14];
    npcs[54] = ["Aubury", "I think he might be a shop keeper", "", null, false, 0, 0, 0, 3];
    return {
        npcs,
        objects: [["flax", "A flax plant", "WalkTo", "pick", 1, 1]],
        doors: [["web", "A spider's web", "WalkTo", "Examine"]],
        flags: {
            rightClickBank: {npcs: {"0": {"2": "Bank"}}},
            spawnAuctionNpcs: {npcs: {"0": {"3": "Collect"}}},
            rightClickTrade: {npcs: {"54": {"2": "Trade"}}},
            batchProgression: {objects: {"0": {"2": "pick", "3": "Examine"}}},
            leftclickWebs: {doors: {"0": {"2": "Slice", "3": "WalkTo"}}},
        },
    };
}

void test("the client's own definitions with every flag off", () => {
    const e = entitiesFor(json(), AUTHENTIC_FLAGS, () => false);
    assert.deepEqual(e.npc(0), {
        name: "Banker",
        description: "He can look after my money",
        command1: "",
        command2: null,
        attackable: false,
        attack: 11,
        strength: 8,
        defense: 7,
        hits: 14,
    });
    assert.deepEqual(e.object(0), {
        name: "flax",
        description: "A flax plant",
        command1: "WalkTo",
        command2: "pick",
        w: 1,
        h: 1,
    });
    assert.equal(e.door(0)?.command1, "WalkTo");
    assert.equal(e.npc(900), null);
});

void test("each flag on lays its changes over them, together", () => {
    const flags = {
        ...AUTHENTIC_FLAGS,
        rightClickBank: true,
        spawnAuctionNpcs: true,
        batchProgression: true,
        leftclickWebs: true,
    };
    const e = entitiesFor(json(), flags, () => false);
    assert.equal(e.npc(0)?.command1, "Bank");
    assert.equal(e.npc(0)?.command2, "Collect");
    assert.deepEqual([e.object(0)?.command1, e.object(0)?.command2], ["pick", "Examine"]);
    assert.equal(e.door(0)?.command1, "Slice");
    assert.equal(e.npc(54)?.command1, "");
});

void test("Rune Mysteries done on a runecraft realm: Aubury and Sedridor teleport", () => {
    const flags = {...AUTHENTIC_FLAGS, runecraft: true, rightClickTrade: true};
    const done = entitiesFor(json(), flags, (id) => id === 50);
    assert.deepEqual([done.npc(54)?.command1, done.npc(54)?.command2], ["Teleport", "Trade"]);
    assert.equal(done.npc(803)?.command1, "Teleport");
    const notYet = entitiesFor(json(), flags, () => false);
    assert.deepEqual([notYet.npc(54)?.command1, notYet.npc(54)?.command2], ["Trade", null]);
    const noRunecraft = entitiesFor(json(), {...flags, runecraft: false}, () => true);
    assert.equal(noRunecraft.npc(803)?.command1, "");
});
