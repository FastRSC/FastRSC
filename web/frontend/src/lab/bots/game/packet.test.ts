// `bot.packet`'s commands on the lab's world, on both realms: a bank's deposits and withdrawals made by hand, several a
// tick, and a command the client could not write, which stops the script.
import assert from "node:assert/strict";
import {itemId} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {BANK} from "./ready.ts";
import {LabSession, type LabBot} from "./session.ts";

const COINS = itemId("Coins");
const AXE = itemId("Iron Axe");

/** The bot at the bank holding 100 coins and 3 axes, running `body` each tick once its bank is open. */
const script = (body: string) => `let step = 0;
export function onTick(): Action {
    return bot.openBank() ?? banking();
}
function banking(): Action {
    ${body}
}
export const scriptConfig = {lab: {start: {x: ${String(BANK.x)}, y: ${String(BANK.y)}}, inventory: [
    {item: ItemId.COINS, amount: 100},
    {item: ItemId.IRON_AXE, amount: 1},
    {item: ItemId.IRON_AXE, amount: 1},
    {item: ItemId.IRON_AXE, amount: 1},
]}};
`;

async function started(realm: Realm, name: string, src: string): Promise<{s: LabSession; b: LabBot}> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["script.ts", src]]),
        bots: [{name, entry: "script.ts"}],
    });
    return {s, b: s.bot(name) ?? assert.fail("no bot")};
}

/** Steps `s` until `until` holds, `max` ticks at most; whether it came to. */
async function until(s: LabSession, holds: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !holds(); i++) await s.step();
    return holds();
}

/** The engine's inventory of the bot: each item's id and amount. */
const pack = (b: LabBot) => (b.report?.inventory ?? []).map(([id, amount]) => [id, amount]);

// The whole of it in one tick, its three axes and its coins; then back, part of each.
const BANKING = `if (step === 0) {
        step = 1;
        return [
            bot.packet.bankDeposit(ItemId.COINS, 100),
            bot.packet.bankDeposit(ItemId.IRON_AXE, 1),
            bot.packet.bankDeposit(ItemId.IRON_AXE, 1),
            bot.packet.bankDeposit(ItemId.IRON_AXE, 1),
        ];
    }
    if (step === 1 && bot.count(ItemId.IRON_AXE) === 0 && bot.count(ItemId.COINS) === 0) {
        step = 2;
        return [bot.packet.bankWithdraw(ItemId.COINS, 40), bot.packet.bankWithdraw(ItemId.IRON_AXE, 2)];
    }
    return step === 2 && bot.count(ItemId.COINS) === 40 ? bot.stop("banked") : idle();`;

for (const realm of REALMS) {
    void worldTest(`a bot banks by hand with bot.packet, four deposits in a tick, on ${realm}`, async () => {
        const {s, b} = await started(realm, "Labpacket", script(BANKING));
        const ended = await until(s, () => b.stopped !== null, 80);
        const at = {step: b.state["script.ts#step"], pack: pack(b), bank: (await s.character("Labpacket"))?.bank};
        assert.ok(ended, `the script came to its end: ${JSON.stringify(at)}`);
        assert.equal(b.stopped, "banked");
        assert.deepEqual(
            pack(b).sort((p, q) => (p[0] ?? 0) - (q[0] ?? 0)),
            [
                [COINS, 40],
                [AXE, 1],
                [AXE, 1],
            ].sort((p, q) => (p[0] ?? 0) - (q[0] ?? 0)),
        );
        const bank = (await s.character("Labpacket"))?.bank ?? [];
        assert.equal(bank.find((i) => i.item === COINS)?.amount, 60);
        assert.equal(bank.find((i) => i.item === AXE)?.amount, 1);
        s.close();
    });

    void worldTest(`a packet the client could not write stops the script with why, on ${realm}`, async () => {
        const {s, b} = await started(realm, "Labbadpacket", script(`return bot.packet.bankDeposit(ItemId.COINS, -1);`));
        assert.ok(await until(s, () => b.stopped !== null, 80), "stopped");
        assert.equal(b.stopped, "Error: bot.packet.bankDeposit: amount is not a whole number from 0 to 2147483647.");
        assert.equal(
            (await s.character("Labbadpacket"))?.bank.find((i) => i.item === COINS),
            undefined,
        );
        s.close();
    });
}
