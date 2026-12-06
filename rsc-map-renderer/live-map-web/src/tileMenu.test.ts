import assert from "node:assert/strict";
import {test} from "node:test";
import {botMenu, menuWanted, TILE_MENU_PRIO, tileMenuEntries} from "../../viewer/src/tileMenu.ts";

const run = () => undefined;
const teleport = () => [{verb: "Teleport", target: "here", run}];

void test("without a tile menu, only a selected bot's tools open the menu, as before", () => {
    assert.equal(menuWanted({}), false);
    assert.equal(menuWanted({menu: true, walkTool: true}), false);
    assert.equal(menuWanted({selectedBot: "a"}), false);
    assert.equal(menuWanted({selectedBot: "a", menu: true}), true);
    assert.equal(menuWanted({selectedBot: "a", walkTool: true}), true);
    assert.equal(menuWanted({selectedBot: "a", useItem: {id: 1}}), true);
});

void test("a tile menu opens the menu with a bot selected or none, the bot's actions only where asked for", () => {
    assert.equal(menuWanted({tileMenu: teleport}), true);
    assert.equal(menuWanted({selectedBot: "a", tileMenu: teleport}), true);
    assert.equal(botMenu({selectedBot: "a"}), false);
    assert.equal(botMenu({selectedBot: "", menu: true}), false);
    assert.equal(botMenu({selectedBot: "a", menu: true}), true);
    assert.equal(botMenu({selectedBot: "a", useItem: {id: 1}}), true);
});

void test("a tile menu is asked for the tile with its z absolute, its entries yellow and after the bot's", () => {
    const asked: {x: number; z: number; floor: number}[] = [];
    const entries = tileMenuEntries(
        (tile) => {
            asked.push(tile);
            return teleport();
        },
        120,
        500,
        2,
    );
    assert.deepEqual(asked, [{x: 120, z: 500 + 2 * 944, floor: 2}]);
    assert.deepEqual(entries, [{verb: "Teleport", target: "here", tcolor: "#ff0", prio: TILE_MENU_PRIO, run}]);
    assert.deepEqual(tileMenuEntries(undefined, 120, 500, 0), []);
});
