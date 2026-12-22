import assert from "node:assert/strict";
import {test} from "node:test";
import type {DefKind} from "../lang/api.ts";
import {defCount, defName, named} from "./index.ts";

const KINDS: DefKind[] = ["item", "npc", "scenery", "wall", "prayer", "spell"];

/** The ids `named` answers, as a scan of every def finds them. */
function scanned(kind: DefKind, name: string): number[] {
    const ids: number[] = [];
    for (let id = 0; id < defCount(kind); id++) if (defName(kind, id) === name) ids.push(id);
    return ids;
}

void test("a def found by its name is each def so named, in id order, as a scan of every def finds them", () => {
    for (const kind of KINDS) {
        const names = new Set<string>();
        for (let id = 0; id < defCount(kind); id++) names.add(defName(kind, id));
        assert.ok(names.size > 0, kind);
        const others = ["", " ", "nothing", "Bronze Axe ", ...[...names].slice(0, 20).map((n) => n.toUpperCase())];
        for (const name of [...names, ...others, ...[...names].slice(0, 20).map((n) => `${n}x`)]) {
            assert.deepEqual(named(kind, name), scanned(kind, name), `${kind} ${JSON.stringify(name)}`);
        }
        // What it answers is the caller's own.
        const first = [...names][0];
        named(kind, first).push(-1);
        assert.deepEqual(named(kind, first), scanned(kind, first));
    }
});
