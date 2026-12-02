import assert from "node:assert/strict";
import {test} from "node:test";
import {groundItemHover, groundItemName, nameGroundItems} from "../../viewer/src/groundItemText.ts";

// What any item text must never carry: an id, in any of the shapes it has taken.
const ID = /\bid\b|#\d|\(\d+\)/i;

void test("a ground item is labelled by its definition's name, with no id", () => {
    const [coins, unknown] = nameGroundItems(
        [
            {id: 10, x: 1, z: 2, name: null},
            {id: 99999, x: 1, z: 2, name: null},
        ],
        {"10": "Coins"},
    );
    assert.equal(coins.name, "Coins");
    assert.equal(groundItemHover(coins.name, 120, 505), "Coins · tile 120,505");
    assert.equal(groundItemHover(coins.name, 120, 505, 4467939, 3), "Coins 4,467,939 +3 more · tile 120,505");
    assert.equal(groundItemName(unknown.name), "Item");
    for (const text of [groundItemHover(coins.name, 1, 2), groundItemHover(unknown.name, 1, 2), groundItemName(null)]) {
        assert.doesNotMatch(text, ID, text);
    }
});

void test("a name the feed already carries is kept", () => {
    const [g] = nameGroundItems([{id: 10, x: 0, z: 0, name: "Coins"}], {"10": "Something else"});
    assert.equal(g.name, "Coins");
});
