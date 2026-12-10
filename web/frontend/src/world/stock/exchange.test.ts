import assert from "node:assert/strict";
import {test} from "node:test";
import {DuelScreen, exchangeOrigin, formatItemCount, freeSlotsAfter, offerValue, TradeScreen} from "./exchange.ts";
import {
    AMOUNT_X,
    AUTHENTIC_FLAGS,
    emptyModel,
    type Command,
    type Exchange,
    type GuiModel,
    type ItemInfo,
} from "./model.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

/** The client's own screen, where the dialogs sit at 22, 36. */
const W = 512;
const H = 346;

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    33: {name: "Air-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 4},
    81: {name: "Rune 2-handed Sword", stackable: false, command: null, wearable: true, wield: true, basePrice: 125000},
};

function exchange(over: Partial<Exchange> = {}): Exchange {
    return {
        stage: "offer",
        withName: "Zezima",
        theirs: [{id: 33, amount: 25, noted: false}],
        mine: [
            {id: 10, amount: 500, noted: false},
            {id: 20, amount: 1, noted: false},
        ],
        rules: [false, true, false, false],
        accepted: false,
        otherAccepted: false,
        ...over,
    };
}

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 81, amount: 1, noted: false, wielded: true},
        ],
        ...over,
    };
}

interface Result {
    sent: Command[];
    menu: {label: string; actor: string; priority: number; command: Command | null}[];
    click: number;
}

/** One frame of `screen` with the pointer at `x`, `y` and `click` (1 left, 2 right). */
function run(screen: {draw(f: Frame): void}, m: GuiModel, x: number, y: number, click = 0, w = W, h = H): Result {
    const out: Result = {sent: [], menu: [], click: 0};
    const f: Frame = {
        s: new Surface(w, h, stockAssets().fonts),
        a: stockAssets(),
        model: m,
        host: {num: (n) => n.toLocaleString("en-GB"), command: (c) => out.sent.push(c)},
        pointer: {x, y, down: 0},
        click,
        menu: (label, actor, priority, command) => out.menu.push({label, actor, priority, command}),
    };
    screen.draw(f);
    out.click = f.click;
    return out;
}

/** The middle of the inventory grid's slot `i`, and of the offer grid's slot `i` from its top `top`. */
const inv = (i: number): [number, number] => [22 + 217 + (i % 5) * 49 + 24, 36 + 31 + Math.trunc(i / 5) * 34 + 16];
const offered = (i: number, top = 31): [number, number] => [
    22 + 9 + (i % 4) * 49 + 24,
    36 + top + Math.trunc(i / 4) * 34 + 16,
];

void test("the dialogs keep the client's place on its own screen and are centred on a larger one", () => {
    assert.deepEqual(exchangeOrigin(new Surface(W, H, [])), {x: 22, y: 36});
    assert.deepEqual(exchangeOrigin(new Surface(765, 503, [])), {x: 148, y: 114});
});

void test("a left click on the trade offers, removes, accepts and declines", () => {
    const t = new TradeScreen();
    const m = model({trade: exchange()});
    let r = run(t, m, ...inv(1), 1);
    assert.deepEqual(r.sent, [{kind: "trade_offer", slot: 1, amount: 1}]);
    assert.equal(r.click, 0);
    assert.deepEqual(run(t, m, ...inv(7), 1).sent, [], "past the inventory's last item");
    assert.deepEqual(run(t, m, ...offered(1), 1).sent, [{kind: "trade_remove", index: 1, amount: 1}]);
    assert.deepEqual(run(t, m, 22 + 250, 36 + 248, 1).sent, [{kind: "trade_accept"}]);
    assert.deepEqual(run(t, m, 22 + 420, 36 + 248, 1).sent, [{kind: "trade_decline"}]);
    r = run(t, m, 5, 5, 2);
    assert.deepEqual(r.sent, [{kind: "trade_decline"}], "either button outside the dialog declines");
    assert.equal(r.click, 0);
    assert.deepEqual(run(t, m, 22 + 100, 36 + 265, 1).sent, [{kind: "trade_decline"}], "under the client's 262");
    assert.deepEqual(run(t, m, ...inv(1)).sent, [], "no click, no command");
});

void test("a right click on the trade builds the client's menu on the item's first slot", () => {
    const t = new TradeScreen();
    const m = model({trade: exchange()});
    let r = run(t, m, ...inv(2), 2);
    assert.equal(r.click, 2, "the right click is left for the menu");
    assert.deepEqual(
        r.menu.map((e) => e.label),
        ["Offer 1", "Offer 5", "Offer 10", "Offer All", "Offer X"],
    );
    assert.equal(r.menu[0].actor, "@lre@Bones");
    assert.deepEqual(
        r.menu.map((e) => e.command),
        [1, 5, 10, 2, AMOUNT_X].map((amount) => ({kind: "trade_offer", slot: 1, amount})),
    );
    r = run(t, m, ...inv(0), 2);
    assert.deepEqual(r.menu[3].command, {kind: "trade_offer", slot: 0, amount: 1063}, "a stack's All is the stack");
    r = run(t, m, ...offered(0), 2);
    assert.deepEqual(
        r.menu.map((e) => e.label),
        ["Remove 1", "Remove 5", "Remove 10", "Remove All", "Remove X"],
    );
    assert.deepEqual(r.menu[3].command, {kind: "trade_remove", index: 0, amount: 500});
    r = run(t, m, 22 + 300, 36 + 250, 2);
    assert.deepEqual(r.menu, []);
    assert.equal(r.click, 0);
});

void test("a family not sent its own offer has an empty grid to click", () => {
    const t = new TradeScreen();
    const m = model({trade: exchange({mine: null})});
    assert.deepEqual(run(t, m, ...offered(0), 1).sent, []);
    assert.deepEqual(run(t, m, ...offered(0), 2).menu, []);
});

void test("the trade's confirm accepts, declines, and declines on a click outside", () => {
    const t = new TradeScreen();
    const m = model({trade: exchange({stage: "confirm"})});
    assert.deepEqual(run(t, m, 22 + 100, 36 + 248, 1).sent, [{kind: "trade_confirm"}]);
    assert.deepEqual(run(t, m, 22 + 400, 36 + 248, 1).sent, [{kind: "trade_decline"}]);
    assert.deepEqual(run(t, m, 5, 5, 1).sent, [{kind: "trade_decline"}]);
    assert.deepEqual(run(t, m, 5, 5, 2).sent, [], "the right button does nothing here");
});

void test("the duel stakes, removes, toggles its rules, accepts and declines", () => {
    const d = new DuelScreen();
    const m = model({duel: exchange()});
    assert.deepEqual(run(d, m, ...inv(0), 1).sent, [{kind: "duel_offer", slot: 0, amount: 1}]);
    assert.deepEqual(run(d, m, ...offered(1), 1).sent, [{kind: "duel_remove", index: 1, amount: 1}]);
    assert.deepEqual(run(d, m, 22 + 98, 36 + 226, 1).sent, [{kind: "duel_rule", rule: 0, on: true}]);
    assert.deepEqual(run(d, m, 22 + 98, 36 + 245, 1).sent, [{kind: "duel_rule", rule: 1, on: false}]);
    assert.deepEqual(run(d, m, 22 + 196, 36 + 226, 1).sent, [{kind: "duel_rule", rule: 2, on: true}]);
    assert.deepEqual(run(d, m, 22 + 196, 36 + 245, 1).sent, [{kind: "duel_rule", rule: 3, on: true}]);
    assert.deepEqual(run(d, m, 22 + 250, 36 + 248, 1).sent, [{kind: "duel_accept"}]);
    assert.deepEqual(run(d, m, 22 + 420, 36 + 248, 1).sent, [{kind: "duel_decline"}]);
    assert.deepEqual(run(d, m, 5, 5, 1).sent, [{kind: "duel_decline"}]);
    const r = run(d, m, ...inv(3), 2);
    assert.deepEqual(
        r.menu.map((e) => `${e.label} ${e.actor}`),
        ["Stake 1", "Stake 5", "Stake 10", "Stake All", "Stake X"].map((l) => `${l} @lre@Rune 2-handed Sword`),
    );
    assert.equal(r.menu[0].priority, 3);
});

void test("with the equipment tab the duel's toggles switch the grid, whose clicks stake the worn items", () => {
    const d = new DuelScreen();
    const m = model({
        duel: exchange(),
        flags: {...AUTHENTIC_FLAGS, equipmentTab: true},
        equipment: new Map([[4, {id: 81, amount: 1}]]),
    });
    const r = run(d, m, 22 + 360, 36 + 245, 2);
    assert.equal(d.equipMode, true);
    assert.equal(r.click, 0);
    assert.deepEqual(r.sent, []);
    assert.deepEqual(run(d, m, ...inv(0), 1).sent, [{kind: "duel_offer_equipment", index: 0, amount: 1}]);
    assert.deepEqual(run(d, m, ...inv(1), 1).sent, [], "one item worn");
    assert.deepEqual(run(d, m, 22 + 330, 36 + 245, 1).sent, []);
    assert.equal(d.equipMode, false);
    assert.deepEqual(run(d, m, ...inv(0), 1).sent, [{kind: "duel_offer", slot: 0, amount: 1}]);
});

void test("a right click on a worn item stakes the worn item at its first unworn copy's inventory index", () => {
    const d = new DuelScreen();
    d.equipMode = true;
    const equipment = new Map([
        [4, {id: 81, amount: 1}],
        [7, {id: 20, amount: 1}],
    ]);
    const held = (id: number, noted = false) => ({id, amount: 1, noted, wielded: false});
    const flags = {...AUTHENTIC_FLAGS, equipmentTab: true};
    const at = (inventory: GuiModel["inventory"], worn: number): Result =>
        run(d, model({duel: exchange(), flags, equipment, inventory}), ...inv(worn), 2);

    let r = at([held(10), held(20)], 0);
    assert.equal(r.click, 2, "the right click is left for the menu");
    assert.deepEqual(r.menu, [{label: "Stake", actor: "@lre@Rune 2-handed Sword", priority: 3, command: null}]);
    r = at([held(20), held(10)], 1);
    assert.deepEqual(
        r.menu.map((e) => e.command),
        [{kind: "duel_offer_equipment", index: 0, amount: 1}],
        "the Bones' copy is at index 0, which is the sword's place among the worn items",
    );
    assert.deepEqual(at([held(10), held(20)], 1).menu[0].command, {kind: "duel_offer_equipment", index: 1, amount: 1});
    assert.equal(
        at([held(10), held(33), held(20)], 1).menu[0].command,
        null,
        "the copy's index is past the worn items",
    );
    assert.equal(at([held(20, true)], 1).menu[0].command, null, "a noted copy is not looked up");
    assert.deepEqual(at([held(20)], 2).menu, [], "past the worn items");
    assert.deepEqual(at([held(20)], 2).click, 0);
});

void test("the duel's confirm accepts and declines, and a click outside sends the trade's decline", () => {
    const d = new DuelScreen();
    const m = model({duel: exchange({stage: "confirm"})});
    assert.deepEqual(run(d, m, 22 + 100, 36 + 248, 1).sent, [{kind: "duel_confirm"}]);
    assert.deepEqual(run(d, m, 22 + 400, 36 + 248, 1).sent, [{kind: "duel_decline"}]);
    assert.deepEqual(run(d, m, 5, 5, 1).sent, [{kind: "trade_decline"}]);
});

void test("an offer's value sums base price times amount", () => {
    const m = model();
    assert.equal(offerValue(m, exchange().mine ?? []), 501);
    assert.equal(
        offerValue(m, [
            {id: 33, amount: 25, noted: false},
            {id: 81, amount: 2, noted: true},
            {id: 999, amount: 7, noted: false},
        ]),
        250100,
    );
});

void test("the free slots count a stack as one slot, kept while some of it stays", () => {
    const m = model();
    assert.equal(freeSlotsAfter(m, [], []), 26);
    assert.equal(freeSlotsAfter(m, [{id: 10, amount: 500, noted: false}], []), 26, "part of a stack");
    assert.equal(freeSlotsAfter(m, [{id: 10, amount: 1063, noted: false}], []), 27, "the whole stack");
    assert.equal(freeSlotsAfter(m, [{id: 20, amount: 1, noted: false}], []), 27, "one of two bones");
    assert.equal(freeSlotsAfter(m, [], [{id: 10, amount: 5, noted: false}]), 26, "onto the stack held");
    assert.equal(
        freeSlotsAfter(m, [{id: 10, amount: 1063, noted: false}], [{id: 10, amount: 5, noted: false}]),
        26,
        "the stack given and another taken",
    );
    assert.equal(freeSlotsAfter(m, [], [{id: 20, amount: 1, noted: true}]), 25, "a note is a stack of its own");
    assert.equal(
        freeSlotsAfter(
            m,
            [],
            [
                {id: 81, amount: 1, noted: false},
                {id: 81, amount: 1, noted: false},
                {id: 33, amount: 100, noted: false},
            ],
        ),
        23,
    );
});

void test("the confirm screens' amounts are the client's", () => {
    assert.equal(formatItemCount(999), "999");
    assert.equal(formatItemCount(1000), "@cya@1K @whi@(1,000)");
    assert.equal(formatItemCount(123456), "@cya@123K @whi@(123,456)");
    assert.equal(formatItemCount(12345678), "@gre@12 million @whi@(12,345,678)");
    assert.equal(formatItemCount(123456789), "@gre@123 million @whi@(123,456,789)");
});

void test("both screens draw both stages, the trade's header in the client's blue and the duel's in its red", () => {
    for (const stage of ["offer", "confirm"] as const) {
        for (const mine of [exchange().mine, null]) {
            const e = exchange({stage, mine, accepted: true, otherAccepted: true});
            for (const [w, h] of [
                [W, H],
                [765, 503],
            ]) {
                assert.doesNotThrow(() => run(new TradeScreen(), model({trade: e}), ...offered(0), 0, w, h));
                assert.doesNotThrow(() => run(new DuelScreen(), model({duel: e}), ...offered(4, 124), 0, w, h));
            }
        }
    }
    const s = new Surface(W, H, stockAssets().fonts);
    const frame = (m: GuiModel): Frame => ({
        s,
        a: stockAssets(),
        model: m,
        host: {num: String, command: () => undefined},
        pointer: {x: -1, y: -1, down: 0},
        click: 0,
        menu: () => undefined,
    });
    new TradeScreen().draw(frame(model({trade: exchange()})));
    assert.equal(s.pixels[36 * W + 400] & 0xffffff, 192);
    s.clear();
    new DuelScreen().draw(frame(model({duel: exchange()})));
    assert.equal(s.pixels[36 * W + 400] & 0xffffff, 0xc90b1d);
});
