// Two lab bots in one run trade: a trade request answered, both offers made, accepted and confirmed, and the items
// moved; and what each read of it on the way. That a window that opened clears the requests, and the requests kept,
// are the engine's (bot-lang-rs/engine trading.rs). The scripts find each other by name: the seller with
// `bot.player`, the buyer with `bot.players` of the names that asked.
import assert from "node:assert/strict";
import {itemId} from "../gamedata/index.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, type LabBot} from "./session.ts";

/** Asks the buyer to trade, offers 100 coins for what it offers, and accepts and confirms once it has; stops once it
 * holds the axe. */
const SELLER = `let screens = "";
let last = "";
export function onTick(): Action {
    const w = bot.tradeWindow;
    if (w === undefined) {
        if (bot.count(ItemId.BRONZE_AXE) > 0) return bot.stop("Traded");
        const p = bot.player("Labbuyer");
        if (p === undefined) return idle();
        return bot.tradeWith(p);
    }
    if (w.screen != last) {
        last = w.screen;
        screens = screens + w.screen;
    }
    if (w.screen == "offer") {
        if (w.ours.length == 0) return bot.offer(ItemId.COINS, 100);
        if (w.theirs.length == 0 || w.accepted) return idle();
        return bot.acceptTrade();
    }
    return w.accepted ? idle() : bot.acceptTrade();
}

export const scriptConfig = {lab: {start: {x: 505, y: 441}, inventory: [{item: ItemId.COINS, amount: 500}]}};
`;

/** Answers the seller's request, offers its axe, and accepts once the seller has; stops once it holds the coins, the
 * trade window closed. */
const BUYER = `let asked = "";
let partner = "";
let theirs = "";
export function onTick(): Action {
    const w = bot.tradeWindow;
    if (w === undefined) {
        if (bot.count(ItemId.COINS) >= 100) return bot.stop("Traded");
        for (const r of bot.tradeRequests) {
            for (const p of bot.players([r.name])) {
                asked = r.name + (r.askedAt?.isAfter(bot.now) ? " ahead" : " asked");
                return bot.tradeWith(p);
            }
        }
        return idle();
    }
    partner = w.name;
    if (w.theirs.length > 0) theirs = w.theirs[0].amount + " " + w.theirs[0].def.name;
    if (w.screen == "offer") {
        if (w.ours.length == 0) return bot.offer(ItemId.BRONZE_AXE, 1);
        if (!w.theyAccepted || w.accepted) return idle();
        return bot.acceptTrade();
    }
    return w.accepted ? idle() : bot.acceptTrade();
}

export const scriptConfig = {lab: {start: {x: 505, y: 441}, inventory: [{item: ItemId.BRONZE_AXE, amount: 1}]}};
`;

/** How many of `id` the bot's engine has it holding. */
const holding = (b: LabBot, id: number) =>
    (b.report?.inventory ?? []).filter(([i]) => i === id).reduce((n, [, amount]) => n + amount, 0);

void worldTest("two bots trade: request, offers, accept, confirm, items moved", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files: new Map([
            ["seller.ts", SELLER],
            ["buyer.ts", BUYER],
        ]),
        bots: [
            {name: "Labseller", entry: "seller.ts"},
            {name: "Labbuyer", entry: "buyer.ts"},
        ],
    });
    const seller = s.bot("Labseller") ?? assert.fail();
    const buyer = s.bot("Labbuyer") ?? assert.fail();
    const COINS = itemId("Coins");
    const AXE = itemId("bronze Axe");
    for (let i = 0; i < 60 && (seller.stopped === null || buyer.stopped === null); i++) await s.step();
    assert.equal(seller.stopped, "Traded", "the seller holds the axe");
    assert.equal(buyer.stopped, "Traded", "the buyer holds the coins, its trade window none");
    assert.equal(holding(seller, COINS), 400);
    assert.equal(holding(seller, AXE), 1);
    assert.equal(holding(buyer, COINS), 100);
    assert.equal(holding(buyer, AXE), 0);
    assert.equal(buyer.state["buyer.ts#asked"], "Labseller asked");
    assert.equal(buyer.state["buyer.ts#partner"], "Labseller", "the partner named on both screens");
    assert.equal(buyer.state["buyer.ts#theirs"], "100 Coins");
    assert.equal(seller.state["seller.ts#screens"], "offerconfirm");
    assert.equal(buyer.report?.trade, null, "no window open");
    const ch = await s.character("Labbuyer");
    assert.equal(ch?.inventory.find((h) => h.item === COINS)?.amount, 100, "the world's buyer holds the coins");
    s.close();
});
