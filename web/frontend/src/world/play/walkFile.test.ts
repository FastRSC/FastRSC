import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import {test} from "node:test";
import {worldTest} from "../../lab/bots/game/nodeWorld.ts";
import {crossingsOf, readWalkCrossings} from "./walkFile.ts";

const COINS = 10;
const BRONZE_LONG_SWORD = 70;
const SHARK = 546;

/** A realm's walker file as the lab's tests route over it (:web:frontend:labNav). */
async function walkFile(realm: string): Promise<Uint8Array> {
    return new Uint8Array(await readFile(new URL(`../../../target/lab-nav/${realm}/walk`, import.meta.url)));
}

void worldTest("a toll gate talks to its guards by id and answers their menu", async () => {
    const f = crossingsOf(readWalkCrossings(await walkFile("radium")));
    const toll = f.crossings["AL_KHARID_BORDER#tollWest"];
    assert.ok(toll.awaits);
    assert.ok(toll.dialog.length > 0);
    assert.ok(toll.npcIds.length > 0, "the guards by id");
    assert.ok(!toll.cutter);
    const e = f.engage["AL_KHARID_BORDER#tollWest"];
    assert.equal(e.k, "npc");
    assert.deepEqual(e.npcs, [], "the toll names no spawn: its guards are found by id");
});

void worldTest("an amulet's rub answers its menu with its destination", async () => {
    const f = crossingsOf(readWalkCrossings(await walkFile("radium")));
    assert.deepEqual(f.crossings.DRAGONSTONE_AMULET_EDGEVILLE.dialog[0], ["edgeville"]);
});

void worldTest("a web is cut with the best cutter carried", async () => {
    const f = crossingsOf(readWalkCrossings(await walkFile("radium")));
    assert.ok(Object.values(f.crossings).some((c) => c.cutter));
    assert.equal(f.knife, 13);
    assert.ok(f.meleeWeapons.length > 0);
    assert.ok(!f.meleeWeapons.includes(f.knife));
});

void worldTest("Entrana's monk refuses the notes of the gear he refuses, and the gear carried", async () => {
    const f = crossingsOf(readWalkCrossings(await walkFile("radium")));
    assert.deepEqual(f.crossings.PORT_SARIM_ENTRANA_SHIP_MONK.refusesNotes, ["NOT_CARRYING_COMBAT_GEAR"]);
    for (const set of [f.noteBans.NOT_CARRYING_COMBAT_GEAR, f.banned.NOT_CARRYING_COMBAT_GEAR]) {
        assert.ok(set.includes(BRONZE_LONG_SWORD), "a sword");
        assert.ok(!set.includes(COINS), "coins pass");
    }
    assert.deepEqual(f.crossings["AL_KHARID_BORDER#tollWest"].refusesNotes, [], "the toll takes notes");
    assert.ok(f.meals.includes(SHARK));
});

void worldTest("each crossing says how it is taken, and a scripted one is not among those the walk takes", async () => {
    const w = readWalkCrossings(await walkFile("radium"));
    const f = crossingsOf(w);
    assert.deepEqual(f.engage["CLIMB@139_648"], {
        k: "obj",
        x: 139,
        z: 648,
        dir: -1,
        ids: [5],
        npcs: [],
        act: "click",
        cmd: 1,
        item: -1,
        spell: -1,
        wears: [],
    });
    assert.ok(!("CLIMB@139_648" in f.crossings), "stairs have nothing to say: no menu to answer");
    const scripted = w.transports.filter((t) => t.engage !== null && "bespoke" in t.engage);
    assert.ok(scripted.length > 0, "the world has scripted crossings");
    for (const t of scripted) assert.ok(!(t.name in f.engage) && !(t.name in f.crossings), t.name);
});

void worldTest("each bank stop says what opens it", async () => {
    for (const realm of ["radium", "kimchi"]) {
        const {banks} = crossingsOf(readWalkCrossings(await walkFile(realm)));
        const at = (x: number, z: number) => {
            const b = banks.find((s) => s.x === x && s.z === z);
            assert.ok(b, `${realm}: a bank at ${String(x)},${String(z)}`);
            return b;
        };
        const draynor = at(220, 635);
        assert.equal(draynor.chest, null);
        assert.ok(!draynor.quick);
        assert.equal(draynor.staff.length, 3);
        assert.deepEqual(at(59, 731).chest, [58, 731]);
        assert.ok(!banks.some((b) => b.x === 555 && b.z === 455), "no stop at McGrubor's chest");
        // Falador west's bank, which only ::b opens, where ::b is on: Kimchi's.
        assert.equal(
            banks.some((b) => b.quick),
            realm === "kimchi",
        );
    }
});

void test("a file of another version is refused, naming its header, and a cut one is refused", () => {
    const bytes = new Uint8Array(16);
    bytes.set(new TextEncoder().encode("RSCWALK8"));
    assert.throws(() => readWalkCrossings(bytes), /headed "RSCWALK8"/);
    bytes.set(new TextEncoder().encode("RSCWALK9"));
    assert.throws(() => readWalkCrossings(bytes), /truncated/);
});
