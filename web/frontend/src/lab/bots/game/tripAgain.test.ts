// A trip called again after its window was opened and the bot walked off (bot.openShop, bot.openBank,
// bot.ensureLoadout): it walks straight back and asks again, never idling on what it asked before while the walk away
// goes on.
import assert from "node:assert/strict";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

interface Case {
    what: string;
    /** The call, its window's fact, where the bot starts and where it walks off to. */
    call: string;
    open: string;
    start: [number, number];
    away: [number, number];
    bank?: string;
}

const CASES: Case[] = [
    {
        what: "bot.openShop at Lumbridge's general store",
        call: "bot.openShop(NpcId.SHOPKEEPER_LUMBRIDGE)",
        open: "bot.shopOpen",
        start: [133, 642],
        away: [168, 639],
    },
    {
        what: "bot.openBank at Draynor's bank",
        call: "bot.openBank()",
        open: "bot.bankOpen",
        start: [220, 635],
        away: [221, 660],
    },
    {
        what: "bot.ensureLoadout at Draynor's bank",
        call: "bot.ensureLoadout({items: [{item: ItemId.SLEEPING_BAG, min: 1, target: 1}]})",
        open: "bot.bankOpen",
        start: [220, 635],
        away: [221, 660],
        bank: "bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]",
    },
];

/** Opens the window; once open walks off for a tick; then calls the trip again until the window is open again. */
const script = (c: Case) => `let phase = "open";
export function onTick(): Action {
    if (${c.open}) {
        if (phase === "away") return bot.stop("open again");
        phase = "away";
        return bot.walkTo(${c.away[0]}, ${c.away[1]});
    }
    return ${c.call} ?? idle();
}
export const scriptConfig = {lab: {start: {x: ${c.start[0]}, y: ${c.start[1]}}${c.bank ? `, ${c.bank}` : ""}}};
`;

for (const c of CASES) {
    void worldTest(`${c.what}, called again after walking off, walks back at once and opens again`, async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "1",
            files: new Map([["script.ts", script(c)]]),
            bots: [{name: "Labtrip", entry: "script.ts"}],
        });
        const b = s.bot("Labtrip") ?? assert.fail("no bot");
        const toAway = (at: readonly number[]) => Math.max(Math.abs(at[0] - c.away[0]), Math.abs(at[1] - c.away[1]));
        let left: number | null = null;
        let gone = 0;
        const said: string[] = [];
        for (let i = 0; i < 200 && b.stopped === null; i++) {
            await s.step();
            const at = b.report?.at ?? assert.fail("no report");
            const sent = b.run?.sent ?? [];
            said.push(`${at.join(",")} ${sent.map((x) => `${x.fn}:${x.packet.k}:${x.why}`).join("; ")}`);
            if (left === null) {
                if (sent.some((x) => x.fn === "walkTo")) left = toAway(at);
                continue;
            }
            gone = Math.max(gone, left - toAway(at));
            const idled = sent.find((x) => x.packet.k === "idle");
            assert.equal(idled, undefined, `an idle while the walk off goes on:\n${said.join("\n")}`);
        }
        assert.ok(left !== null, `the window opened:\n${said.join("\n")}`);
        assert.match(b.stopped ?? "", /open again/, `opened again:\n${said.join("\n")}`);
        assert.ok(gone <= 1, `a step toward where it walked off to at most, ${gone} tiles:\n${said.join("\n")}`);
        s.close();
    });
}
