import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {QUEST_ROWS} from "./defs.ts";
import {
    cacheWrites,
    doneCacheFaults,
    LEGENDS_QUEST,
    questDeclarations,
    questList,
    stageTableFaults,
    stagesSet,
} from "./questScan.ts";
import {QUEST_STAGES} from "./quests.ts";

void test("the stage table names each stage the server's quest code sets, and no other", () => {
    assert.ok(stagesSet().size >= 50, "the scan finds the quests' stages");
    assert.deepEqual(stageTableFaults(), []);
    assert.equal(Object.keys(QUEST_STAGES).length, questList().length, "a row for each quest");
});

void test("the scripts' quest names and the lab's quest rows are the server's quest list as make.ts writes them", () => {
    const d = questDeclarations();
    const scripts = new URL("../scripts/defs/", import.meta.url);
    assert.equal(readFileSync(new URL("quests.d.ts", scripts), "utf8"), d.radium, "run gamedata/make.ts");
    assert.equal(readFileSync(new URL("kimchi/quests.d.ts", scripts), "utf8"), d.kimchi, "run gamedata/make.ts");
    assert.deepEqual(
        QUEST_ROWS.map((r) => [...r]),
        questList().map((q) => [q.id, q.name, q.questPoints, q.id > LEGENDS_QUEST]),
    );
    assert.deepEqual(
        QUEST_ROWS.filter((r) => r[3]).map((r) => r[1]),
        ["Peeling the Onion", "Rune mysteries (members)"],
    );
});

void test("the done quests' cache table names keys and values the plugins write, at the quests' done stages", () => {
    const writes = cacheWrites();
    assert.ok(writes.size >= 100, "the scan finds the plugins' cache writes");
    assert.deepEqual([...(writes.get("arrav_gang") ?? [])].sort(), [0, 1], "a constant's value");
    assert.ok(writes.get("famcrest_gauntlets")?.has(3), "an enum's id");
    assert.deepEqual(doneCacheFaults(), []);
});
