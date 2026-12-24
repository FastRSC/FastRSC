// bot.openBank with another NPC's conversation open, and how each realm opens the bank: Kimchi by the banker's Bank
// command, Radium by the banker's menu.
import assert from "node:assert/strict";
import {REALMS, type Realm} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, type LabBot} from "./session.ts";

const variable = (b: LabBot, name: string) => b.state[`script.ts#${name}`];

async function started(realm: Realm, name: string, src: string): Promise<{s: LabSession; b: LabBot}> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["script.ts", src]]),
        bots: [{name, entry: "script.ts"}],
    });
    return {s, b: s.bot(name) ?? assert.fail("no bot")};
}

/**
 * Talks to Seers' bartender, then calls bot.openBank each tick from when the bartender's menu is open (`menu`) or from
 * the tick after it answers it, while the bartender says his lines (`lines`). The menus it sees on the way, and the
 * ticks it took.
 */
const busy = (mode: "menu" | "lines") => `let phase = "talk";
let open = "no";
let menus = "";
let ticks = 0;
/** \`menus\` and the menu open, its options between bars. */
function seen(): string {
    let line = "";
    for (const o of bot.menu) line = line === "" ? o : \`\${line}|\${o}\`;
    return menus === "" ? line : \`\${menus} / \${line}\`;
}
export function onTick(): Action {
    open = bot.bankOpen ? "yes" : "no";
    if (phase === "talk") {
        const n = bot.nearestNpc(NpcId.BARTENDER_SEERS);
        if (!n) return idle();
        phase = "menu";
        return bot.talkTo(n);
    }
    if (phase === "menu") {
        if (bot.menu.length === 0) return idle();
        menus = seen();
        phase = "bank";
        ${mode === "lines" ? 'return bot.answer("What do you have?");' : ""}
    }
    ticks++;
    if (bot.menu.length > 0) menus = seen();
    return bot.openBank() ?? idle();
}
export const scriptConfig = {lab: {start: {x: 522, y: 451}}};
`;

for (const realm of REALMS) {
    for (const mode of ["menu", "lines"] as const) {
        const what = mode === "menu" ? "its menu open" : "its lines running";
        void worldTest(
            `bot.openBank with the bartender's conversation, ${what}, opens the bank, on ${realm}`,
            async () => {
                const {s, b} = await started(realm, "Labbusy", busy(mode));
                for (let i = 0; i < 150 && variable(b, "open") !== "yes"; i++) await s.step();
                const said = () => `menus ${variable(b, "menus")}; ${b.log.map((l) => l.text).join("\n")}`;
                assert.equal(variable(b, "open"), "yes", `the bank open: ${said()}`);
                assert.match(variable(b, "menus"), /^What do you have\?/, "the bartender's menu seen first");
                const banker = variable(b, "menus").includes("access my bank");
                assert.equal(banker, realm === "radium", `the banker's menu on Radium alone: ${said()}`);
                assert.ok(Number(variable(b, "ticks")) <= 60, `opened in ${variable(b, "ticks")} ticks`);
                assert.equal(b.stopped, null);
                s.close();
            },
        );
    }
}

/** From inside Seers' bank, off its stop tile: opened where it stands, each call's CPU. */
const INSIDE = `let open = "no";
let costs = "";
export function onTick(): Action {
    open = bot.bankOpen ? "yes" : "no";
    const before = bot.cpu.used();
    const act = bot.openBank();
    costs = \`\${costs} \${bot.cpu.used() - before}\`;
    return act ?? idle();
}
export const scriptConfig = {lab: {start: {x: 499, y: 452}}};
`;

for (const realm of REALMS) {
    void worldTest(
        `bot.openBank inside a bank opens it there, its first call under 4,000 CPU, on ${realm}`,
        async () => {
            const {s, b} = await started(realm, "Labinside", INSIDE);
            for (let i = 0; i < 40 && variable(b, "open") !== "yes"; i++) await s.step();
            assert.equal(variable(b, "open"), "yes", "the bank open");
            const costs = variable(b, "costs").trim().split(" ").map(Number);
            assert.ok(costs[0] < 4000, `its first call cost ${String(costs[0])} CPU: ${costs.join(" ")}`);
            assert.ok(Math.max(...costs) < 4000, `its dearest call cost ${String(Math.max(...costs))} CPU`);
            assert.equal(b.stopped, null);
            s.close();
        },
    );
}
