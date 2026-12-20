// `@fastrsc/library`'s walkTo over a route's crossing steps that cast a spell or use an item's own command: each is
// the packet the script's own `bot.cast` or `bot.itemCommand` makes.
import assert from "node:assert/strict";
import {test} from "node:test";
import {itemId} from "../gamedata/index.ts";
import type {ClientView, Fact, Packet, Ref} from "../world.ts";
import {compileModules} from "./compiler.ts";
import {hostOf} from "./host.ts";
import {start, tick} from "./machine.ts";

const WALKER = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(120, 504);
}
`;

const AMULET = itemId("Charged Dragonstone Amulet");

/** A bot at (0, 0) whose route's step this tick has the facts `step`; scenery stands at (3, 3), the amulet in slot 2. */
function viewOf(step: Record<string, Fact>): ClientView {
    return {
        me: (name) => {
            if (name === "route") return {kind: "route", id: 0};
            if (name === "x" || name === "y") return 0;
            if (name === "inCombat") return false;
            throw new Error(`bot.${name}`);
        },
        of: (r: Ref, name) => {
            if (name === "present") return r.id >= 0;
            if (r.kind === "route") {
                if (!(name in step)) throw new Error(`a route's ${name}`);
                return step[name];
            }
            if (name === "def") return r.kind === "slot" ? {def: "item", id: AMULET} : {def: "scenery", id: 0};
            if (name === "x" || name === "y") return 3;
            throw new Error(`a ${r.kind}'s ${name}`);
        },
        test: () => false,
    };
}

/** What walkTo sends a tick over the step `step`. */
function sent(step: Record<string, Fact>): Packet[] {
    const r = compileModules(new Map([["script.ts", WALKER]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    const host = hostOf(viewOf(step), "radium");
    const s = start(r.program, host);
    const t = tick(r.program, s.state, s.consts, host);
    assert.equal(t.error, null);
    return t.sent.map((x) => x.packet);
}

const VARROCK_TELEPORT = 12;

void test("a route's cast step on the bot itself is the spell cast on nothing", () => {
    const step = {kind: "cast", spell: {def: "spell", id: VARROCK_TELEPORT}, on: {kind: "scenery", id: -1}} as const;
    assert.deepEqual(sent(step), [{k: "cast", spell: VARROCK_TELEPORT, on: null}]);
});

void test("a route's cast step on scenery is the spell cast on it", () => {
    const on = {kind: "scenery", id: 7} as const;
    assert.deepEqual(sent({kind: "cast", spell: {def: "spell", id: VARROCK_TELEPORT}, on}), [
        {k: "cast", spell: VARROCK_TELEPORT, on},
    ]);
});

void test("a route's item command step is the item's command by its place among its def's", () => {
    const step = {kind: "itemCommand", item: {kind: "slot", id: 2}, command: "rub"} as const;
    assert.deepEqual(sent(step), [{k: "itemCommand", slot: 2, command: 0}]);
});
