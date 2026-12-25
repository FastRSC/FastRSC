// The library's retreat, as fisher.ts runs it: attacked, the bot waits out the rounds the game holds it in the fight
// for, then walks out, so that the game never refuses its walk.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {REALMS} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

const FISHER = readFileSync(new URL("../scripts/fisher.ts", import.meta.url), "utf8");
/** A player's sprite past the 8 directions: in a fight. */
const FIGHTING = 8;
const REFUSED = "You can't retreat during the first 3 rounds of combat";

for (const realm of REALMS) {
    void worldTest(
        `fisher.ts, attacked, walks out of the fight once the game lets it, not before, on ${realm}`,
        async () => {
            const s = await LabSession.start(nodeWorldSource(realm), {
                seed: "1",
                files: new Map([["fisher.ts", FISHER]]),
                bots: [{name: "Retreater", entry: "fisher.ts"}],
            });
            try {
                const b = s.bot("Retreater") ?? assert.fail("no bot");
                const fighting = () =>
                    (b.report?.view?.players.find((p) => p[0] === b.report?.index)?.[4] ?? 0) >= FIGHTING;
                for (let i = 0; i < 10; i++) await s.step();
                const from = s.tick;
                // The attack poke sets a mugger, aggressive to a character of the fisher's levels, beside the bot.
                s.input({k: "poke", name: "Retreater", poke: {k: "attack"}});
                for (let i = 0; i < 20 && !fighting(); i++) await s.step();
                assert.ok(fighting(), "the mugger attacks");
                const sent: string[] = [];
                for (let i = 0; i < 60 && fighting(); i++) {
                    await s.step();
                    for (const x of b.run?.sent ?? []) sent.push(x.packet.k);
                }
                const lines = b.log.filter((l) => l.server && l.tick >= from).map((l) => `${String(l.tick)} ${l.text}`);
                assert.ok(!fighting(), `out of the fight: ${sent.join(" ")}`);
                assert.ok(sent.includes("walk"), `walked out: ${sent.join(" ")}`);
                assert.deepEqual(
                    lines.filter((l) => l.includes(REFUSED)),
                    [],
                    `no walk the game refused:\n${lines.join("\n")}`,
                );
                assert.equal(b.stopped, null);
            } finally {
                s.close();
            }
        },
    );
}
