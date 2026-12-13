import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {REALMS} from "../lang/api.ts";
import {compile} from "../lang/compiler.ts";
import type {Compiled} from "../lang/ir.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

const text = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");
const LIBRARY = ((r) => {
    if (!r.ok) throw new Error("the library does not compile");
    return r.program;
})(compile(text("library.ts"), null)) satisfies Compiled;
const COINS = 10;
const BRONZE_SWORD = 70;
const ATTACK = 0;
const BLACK_KNIGHTS_FORTRESS = 0;

for (const realm of REALMS) {
    void worldTest(`the lab's panel reads the bot's character and edits it as a staff edit, on ${realm}`, async () => {
        const s = await LabSession.start(nodeWorldSource(realm), {seed: "7", source: text("woodcutter.ts")}, LIBRARY);
        assert.equal(s.quests().find((q) => q.quest === BLACK_KNIGHTS_FORTRESS)?.name, "Black knight's fortress");
        const before = await s.character();
        assert.ok(before, "the bot's character");
        assert.equal(before.skills.length, realm === "kimchi" ? 20 : 18, "its skills");
        const edits: StaffEdit[] = [
            {kind: "cache", key: "lab_note", type: "int", value: "7"},
            {kind: "quest", quest: BLACK_KNIGHTS_FORTRESS, stage: 1},
            {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 50},
            {kind: "stat", skill: ATTACK, current: 30, max: 30},
            {kind: "spawn", to: "inventory", item: BRONZE_SWORD, noted: false, amount: 1},
        ];
        edits.forEach((edit, i) => s.input({k: "character", n: i + 1, edit}));
        await s.applyInputs();
        const answers = s.answers();
        assert.deepEqual(
            answers.map((a) => [a.n, a.refused]),
            edits.map((_, i) => [i + 1, null]),
            "each made",
        );
        assert.deepEqual(s.answers(), [], "each answered once");
        const after = await s.character();
        assert.ok(after);
        assert.deepEqual(
            after.cache.find((c) => c.key === "lab_note"),
            {key: "lab_note", type: "int", value: "7"},
        );
        assert.equal(after.quests.find((q) => q.id === BLACK_KNIGHTS_FORTRESS)?.stage, 1);
        assert.deepEqual(after.skills[ATTACK], {...after.skills[ATTACK], current: 30, max: 30});
        assert.equal(after.inventory.find((h) => h.item === COINS)?.amount, 50);

        // An edit of a slot that no longer holds what it names is refused, nothing made.
        const coins = after.inventory.findIndex((h) => h.item === COINS);
        s.input({
            k: "character",
            n: 6,
            edit: {kind: "remove", from: "inventory", slot: coins, item: COINS, noted: false, expected: 51, amount: 1},
        });
        await s.applyInputs();
        const [refused] = s.answers();
        assert.equal(refused.n, 6);
        assert.ok(refused.refused != null && refused.refused !== "", "refused, with why");
        assert.equal((await s.character())?.inventory[coins].amount, 50, "nothing made");

        // Worn: in the equipment tab on Kimchi, in its slot on Radium; and off again.
        const sword = after.inventory.findIndex((h) => h.item === BRONZE_SWORD);
        const base = {slot: sword, item: BRONZE_SWORD, noted: false, expected: 1};
        s.input({k: "character", n: 7, edit: {kind: "equip", ...base, force: false}});
        await s.applyInputs();
        assert.equal(s.answers()[0].refused, null);
        const worn = await s.character();
        assert.ok(worn);
        if (realm === "kimchi") {
            assert.deepEqual(
                worn.equipment.map((e) => e.item),
                [BRONZE_SWORD],
                "in the equipment tab",
            );
            assert.ok(!worn.inventory.some((h) => h.item === BRONZE_SWORD));
            const at = worn.equipment[0];
            s.input({
                k: "character",
                n: 8,
                edit: {
                    kind: "unequip",
                    from: "equipment",
                    slot: at.slot,
                    item: BRONZE_SWORD,
                    noted: false,
                    expected: 1,
                },
            });
        } else {
            assert.equal(worn.inventory[sword].worn, true, "worn in its slot");
            s.input({k: "character", n: 8, edit: {kind: "unequip", from: "inventory", ...base}});
        }
        await s.applyInputs();
        assert.equal(s.answers()[0].refused, null);
        const off = await s.character();
        assert.ok(off);
        assert.ok(
            off.inventory.some((h) => h.item === BRONZE_SWORD && !h.worn),
            "back in the inventory, not worn",
        );
        assert.deepEqual(off.equipment, []);

        // The bot's client hears of it as the world tells a player of a staff edit.
        await s.step();
        await s.step();
        assert.equal(s.bot.client.held().inventory.find((h) => h.id === COINS)?.amount, 50);
    });
}
