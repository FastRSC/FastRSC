// bot.openShop with another NPC's conversation open, and how each realm opens the shop: Kimchi by the keeper's Trade
// command, Radium by the keeper's menu.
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
 * Talks to the Blue Moon Inn's bartender till his menu shows, then calls bot.openShop for Varrock's general store each
 * tick from when the bartender's menu is open (`menu`) or from the tick after it answers it, while the bartender says
 * his lines (`lines`). The menus it sees on the way, and the ticks it took.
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
    open = bot.shopOpen ? "yes" : "no";
    if (phase === "talk") {
        if (bot.menu.length === 0) {
            const n = bot.nearestNpc(NpcId.BARTENDER_VARROCK);
            return n ? bot.talkTo(n) : idle();
        }
        menus = seen();
        phase = "shop";
        ${mode === "lines" ? 'return bot.answer("A glass of your finest ale");' : ""}
    }
    ticks++;
    if (bot.menu.length > 0) menus = seen();
    return bot.openShop(NpcId.SHOPKEEPER_VARROCK) ?? idle();
}
export const scriptConfig = {lab: {start: {x: 122, y: 520}}};
`;

for (const realm of REALMS) {
    for (const mode of ["menu", "lines"] as const) {
        const what = mode === "menu" ? "its menu open" : "its lines running";
        void worldTest(
            `bot.openShop with the bartender's conversation, ${what}, opens the shop, on ${realm}`,
            async () => {
                const {s, b} = await started(realm, "Labshop", busy(mode));
                for (let i = 0; i < 150 && variable(b, "open") !== "yes"; i++) await s.step();
                const said = () => `menus ${variable(b, "menus")}; ${b.log.map((l) => l.text).join("\n")}`;
                assert.equal(variable(b, "open"), "yes", `the shop open: ${said()}`);
                assert.match(variable(b, "menus"), /^A glass of your finest ale/, "the bartender's menu seen first");
                const keeper = variable(b, "menus").includes("what are you selling");
                assert.equal(keeper, realm === "radium", `the keeper's menu on Radium alone: ${said()}`);
                assert.ok(Number(variable(b, "ticks")) <= 60, `opened in ${variable(b, "ticks")} ticks`);
                assert.equal(b.stopped, null);
                s.close();
            },
        );
    }
}

/** Far from any of Varrock's keepers: a warning, and nothing sent. */
const FAR = `let warned = "no";
function noted(): Action {
    warned = "yes";
    return idle();
}
export function onTick(): Action {
    return bot.openShop(NpcId.SHOPKEEPER_VARROCK) ?? noted();
}
export const scriptConfig = {lab: {start: {x: 501, y: 450}}};
`;

void worldTest("bot.openShop with no keeper in reach warns, naming it", async () => {
    const {s, b} = await started("radium", "Labfar", FAR);
    for (let i = 0; i < 3; i++) await s.step();
    assert.equal(variable(b, "warned"), "yes");
    assert.ok(
        b.log.some((l) => l.text.includes("No Shopkeeper in reach")),
        b.log.map((l) => l.text).join("\n"),
    );
    s.close();
});

/** Opens Lumbridge's general store from a tile inside it, the shopkeeper wandering. */
const LUMBRIDGE = (x: number, y: number) => `export function onTick(): Action {
    return bot.openShop(NpcId.SHOPKEEPER_LUMBRIDGE) ?? bot.stop("open");
}
export const scriptConfig = {lab: {start: {x: ${x}, y: ${y}}}};
`;

for (const [x, y] of [
    [134, 641],
    [130, 639],
    [129, 641],
    [132, 644],
    [136, 645],
    [133, 642],
] as const) {
    void worldTest(
        `bot.openShop from (${x}, ${y}) in Lumbridge's general store opens it, never walking out`,
        async () => {
            const {s, b} = await started("radium", "Labstore", LUMBRIDGE(x, y));
            const at: string[] = [];
            for (let i = 0; i < 60 && b.stopped === null; i++) {
                await s.step();
                const [bx, by] = b.report?.at ?? assert.fail("no report");
                at.push(`${bx},${by}`);
                // The store's floor: north of y 639 is the street the door opens onto.
                assert.ok(bx >= 128 && bx <= 138 && by >= 639 && by <= 647, `out of the store: ${at.join(" ")}`);
            }
            assert.match(b.stopped ?? "", /open/, `opened: ${at.join(" ")}`);
            s.close();
        },
    );
}
