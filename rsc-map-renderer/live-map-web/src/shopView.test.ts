import assert from "node:assert/strict";
import {mkdtempSync, rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {after, before, test} from "node:test";
import {createElement, type FunctionComponent} from "react";
import {renderToStaticMarkup} from "react-dom/server";
import {createServer, type ViteDevServer} from "vite";
import type {OpenWindows, ShopScreen} from "./api";

// The shop drawn to HTML through the page's own Vite config, from a windows field as the live feed sends it.
let vite: ViteDevServer;
let cacheDir: string;
let ShopView: FunctionComponent<Record<string, unknown>>;

before(async () => {
    cacheDir = mkdtempSync(join(tmpdir(), "shop-view-"));
    vite = await createServer({
        configFile: "vite.config.ts",
        cacheDir,
        logLevel: "error",
        appType: "custom",
        optimizeDeps: {noDiscovery: true, include: []},
        server: {middlewareMode: true, hmr: false, ws: false},
    });
    ({ShopView} = await vite.ssrLoadModule("/src/ShopView.tsx"));
});

after(async () => {
    await vite.close();
    rmSync(cacheDir, {recursive: true, force: true});
});

// BotLiveEncoder's windows for a bot at a general store, as Jackson writes them.
const FEED = `{"shop":{"keeper":"Shopkeeper","general":true,"sellModifier":40,"buyModifier":130,"sensitivity":3,
    "items":[{"id":166,"amount":2,"base":3},{"id":10,"amount":0,"base":0},{"id":546,"amount":7,"base":5}]}}`;
const NAMES = {"10": "Coins", "166": "Tinderbox", "546": "Shark"};
const PACK = [
    {id: 10, amount: 1200, worn: false, noted: false},
    {id: 546, amount: 2, worn: false, noted: false},
];

function fed(): ShopScreen {
    const shop = (JSON.parse(FEED) as OpenWindows).shop;
    assert.ok(shop);
    return shop;
}

function draw(screen: ShopScreen): string {
    return renderToStaticMarkup(
        createElement(ShopView, {screen, pack: PACK, defs: NAMES, basePrice: (id: number) => (id === 10 ? 1 : 100)}),
    );
}

const tips = (markup: string) => [...markup.matchAll(/data-tip="([^"]*)"/g)].map(([, t]) => t);

void test("the feed's shop draws under its keeper's name, its stacks in the shop's order, priced as the game does", () => {
    const markup = draw(fed());
    assert.match(markup, /class="item-window-title">Shopkeeper · general store</);
    assert.match(markup, /class="item-window-meta">1,200 gp</);
    assert.deepEqual(tips(markup), [
        // One below rest at sensitivity 3: both prices 3% up, buying at 130% and selling at 40%.
        "Tinderbox: buy for 133 gp, sell for 43 gp (2 in stock)",
        "Coins: none to buy, sell for 0 gp (0 in stock, 1,200 held)",
        // Two over rest: both 6% down.
        "Shark: buy for 124 gp, sell for 34 gp (7 in stock, 2 held)",
    ]);
});

void test("a shop whose keeper the bot did not see is named by its kind", () => {
    const unnamed = {...fed(), keeper: undefined};
    assert.match(draw(unnamed), /class="item-window-title">General store</);
    assert.match(draw({...unnamed, general: false}), /class="item-window-title">Shop</);
});
