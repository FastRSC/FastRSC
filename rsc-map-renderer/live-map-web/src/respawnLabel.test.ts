import assert from "node:assert/strict";
import {test} from "node:test";
import {respawnSuffix} from "../../viewer/src/respawnLabel.ts";

void test("a ghost's plate counts down its respawn; a live NPC's says nothing of one", () => {
    assert.equal(respawnSuffix({ghost: true, respawnTicks: 12}), " · 12t");
    assert.equal(respawnSuffix({ghost: true, respawnTicks: 0}), " · 0t", "due");
    assert.equal(respawnSuffix({ghost: true, respawnTicks: 12, respawnTicksMin: 8}), " · 8–12t", "a window");
    assert.equal(respawnSuffix({ghost: true, respawnTicks: 12, respawnTicksMin: 12, respawnAssumed: true}), " · 12t?");
    assert.equal(respawnSuffix({ghost: true, respawnTicks: null}), "", "a ghost whose respawn is not known");
    assert.equal(respawnSuffix({ghost: false, respawnTicks: 12}), "");
});
