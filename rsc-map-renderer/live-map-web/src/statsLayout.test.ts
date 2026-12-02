import assert from "node:assert/strict";
import {test} from "node:test";
import {clientSkillNames, experienceTable, nextLevelAt, statsLayout} from "./statsLayout.ts";

const at = (cells: ReturnType<typeof statsLayout>, kind: string, skill?: number) =>
    cells.find((c) => c.kind === kind && (skill === undefined || c.skill === skill));

void test("eighteen skills: nine down the left under the heading, nine down the right from its row, then quest points and fatigue", () => {
    const cells = statsLayout(18, true, true);
    assert.deepEqual(at(cells, "heading"), {kind: "heading", col: 0, row: 0});
    assert.deepEqual(at(cells, "skill", 0), {kind: "skill", col: 0, row: 1, skill: 0}, "Attack under Skills");
    assert.deepEqual(at(cells, "skill", 8), {kind: "skill", col: 0, row: 9, skill: 8}, "Woodcut last on the left");
    assert.deepEqual(at(cells, "skill", 9), {kind: "skill", col: 1, row: 0, skill: 9}, "Fletching beside Skills");
    assert.deepEqual(at(cells, "skill", 17), {kind: "skill", col: 1, row: 8, skill: 17}, "Thieving");
    assert.deepEqual(at(cells, "quest"), {kind: "quest", col: 1, row: 9}, "beside Woodcut");
    assert.deepEqual(at(cells, "fatigue"), {kind: "fatigue", col: 0, row: 10});
});

void test("twenty skills: ten a side, the two custom ones last on the right, no fatigue line without fatigue", () => {
    const cells = statsLayout(20, true, false);
    assert.deepEqual(at(cells, "skill", 9), {kind: "skill", col: 0, row: 10, skill: 9}, "Fletching last on the left");
    assert.deepEqual(at(cells, "skill", 19), {kind: "skill", col: 1, row: 9, skill: 19}, "Harvesting");
    assert.deepEqual(at(cells, "quest"), {kind: "quest", col: 1, row: 10});
    assert.equal(at(cells, "fatigue"), undefined);
});

void test("an odd count puts quest points back on the left, fatigue beside them", () => {
    const cells = statsLayout(19, true, true);
    assert.deepEqual(at(cells, "skill", 18), {kind: "skill", col: 1, row: 9, skill: 18});
    assert.deepEqual(at(cells, "quest"), {kind: "quest", col: 0, row: 10});
    assert.deepEqual(at(cells, "fatigue"), {kind: "fatigue", col: 1, row: 10});
});

void test("the client's names: Woodcut on the tab, Woodcutting over its hovered line", () => {
    assert.deepEqual(clientSkillNames("woodcutting"), {short: "Woodcut", long: "Woodcutting"});
    assert.deepEqual(clientSkillNames("HERBLAW"), {short: "Herblaw", long: "Herblaw"});
    assert.deepEqual(clientSkillNames("runecraft"), {short: "Runecraft", long: "Runecraft"});
});

void test("the experience table and the next level, as the client's", () => {
    const table = experienceTable();
    assert.equal(table[0], 83, "level 2");
    assert.equal(table[1], 174, "level 3");
    assert.equal(table[97], 13_034_431, "level 99");
    assert.equal(nextLevelAt(0), 83);
    assert.equal(nextLevelAt(83), 174);
    assert.equal(nextLevelAt(13_034_431), table[98]);
});
