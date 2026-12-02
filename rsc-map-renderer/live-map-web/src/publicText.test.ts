import assert from "node:assert/strict";
import {test} from "node:test";
import {tileThingText} from "./tileText.ts";
import {idRow} from "../../viewer/src/idRow.ts";
import {markLabel} from "../../viewer/src/search/markLabel.ts";
import {routeLine, transportHoverText} from "../../viewer/src/transportText.ts";

// What the public's names, hovers, marks and transport text never carry: a server index or definition id, in any shape
// it has taken. Its cards do number NPCs, objects and items (the world's static data), never a player.
const ID = /#\d|\(\d+\)|\bid\b|\bindex\b/i;
const THING = {name: "Captain Tobias", id: 166, serverIndex: 4321, inCombat: true};

void test("the public's tile hover names NPCs, players, objects and walls without ids or indices", () => {
    for (const kind of ["npc", "player", "object", "wall"] as const) {
        for (const thing of [THING, {...THING, name: null}]) {
            const t = tileThingText(kind, thing, true);
            const text = `${t.name} ${t.note}`;
            assert.doesNotMatch(text, ID, `${kind}: ${text}`);
            assert.doesNotMatch(text, /166|4321/, `${kind}: ${text}`);
        }
    }
    assert.deepEqual(tileThingText("npc", THING, true), {name: "Captain Tobias", note: "combat"});
    assert.deepEqual(tileThingText("npc", {...THING, name: null}, true), {name: "NPC", note: "combat"});
});

void test("the public's cards number NPCs, objects and items by the world's static data, and never a player", () => {
    // An NPC's type id and spawn index in one row; a click copies both.
    assert.deepEqual(idRow(166, 4321), {label: "id", value: "166 · #4321", copy: "166, 4321"});
    // An object's, a boundary's or a ground item's id alone.
    assert.deepEqual(idRow(1183), {label: "id", value: "1183", copy: "1183"});
    assert.equal(idRow(null, null), null);
    // A player's card is built with no id row, and its public name and hover carry none.
    const player = tileThingText("player", {...THING, name: null}, true);
    assert.deepEqual(player, {name: "Player", note: "combat"});
});

void test("staff's tile hover keeps the definition id", () => {
    assert.deepEqual(tileThingText("npc", THING, false), {name: "Captain Tobias", note: "#166 · combat"});
});

void test("a search mark's public label is the name alone", () => {
    const e = {title: "Captain Tobias", npc: {id: 166, serverIndex: 4321}};
    assert.equal(markLabel(e, true), "Captain Tobias");
    assert.doesNotMatch(markLabel(e, true), ID);
    assert.equal(markLabel(e, false), "Captain Tobias (166) #4321");
});

// An engine's or the registry's name for a transport: upper snake case, or a variant or placement suffix.
const ENGINE_NAME = /\b[A-Z0-9]+_[A-Z0-9_]+\b|#\d|@\d/;

void test("a tile's hover names the public its transports as their inspector does, never by an engine name", () => {
    const places = [
        {title: "Captain Tobias", routes: [{action: "Talk to Captain Tobias"}]},
        {title: "Ladder", routes: [{action: "Climb-up"}]},
        {title: "Gate", routes: [{action: "Open"}, {action: "Pay toll"}]},
        {title: "Trapdoor", routes: [{action: null}]},
    ];
    const labels = places.map(transportHoverText);
    assert.deepEqual(labels, ["Talk to Captain Tobias", "Ladder · Climb-up", "Gate", "Trapdoor"]);
    for (const l of labels) {
        assert.doesNotMatch(l, ENGINE_NAME, l);
        assert.doesNotMatch(l, ID, l);
    }
});

void test("a way on reads as its action, where it lands and its fare, with no numbered labels or engine names", () => {
    const lines = [
        routeLine("stairs", {action: "Climb up", x: 704, z: 3285, fare: null}),
        routeLine("boat", {action: "Talk to Captain Tobias", x: 324, z: 713, fare: "30 Coins"}),
        routeLine("boat", {action: null, x: 268, z: 650, fare: null}),
    ].map((l) => `${l.action} → ${l.to}` + (l.fare ? ` · ${l.fare}` : ""));
    assert.deepEqual(lines, [
        "Climb up → 704, 3285 (underground)",
        "Talk to Captain Tobias → 324, 713 · 30 Coins",
        "Board → 268, 650",
    ]);
    for (const l of lines) {
        assert.doesNotMatch(l, /\bway \d/, l);
        assert.doesNotMatch(l, ENGINE_NAME, l);
        assert.doesNotMatch(l, ID, l);
    }
});
