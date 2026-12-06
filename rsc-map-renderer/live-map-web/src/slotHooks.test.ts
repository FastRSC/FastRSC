import assert from "node:assert/strict";
import {mkdtempSync, rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {after, before, test} from "node:test";
import {createElement, type FunctionComponent} from "react";
import {renderToStaticMarkup} from "react-dom/server";
import {createServer, type ViteDevServer} from "vite";

// The item panels drawn to HTML through the page's own Vite config, as a page that embeds them compiles them.
let vite: ViteDevServer;
let cacheDir: string;
let EquipmentDoll: FunctionComponent<Record<string, unknown>>;
let InventoryGrid: FunctionComponent<Record<string, unknown>>;
let BankGrid: FunctionComponent<Record<string, unknown>>;

before(async () => {
    cacheDir = mkdtempSync(join(tmpdir(), "slot-hooks-"));
    vite = await createServer({
        configFile: "vite.config.ts",
        cacheDir,
        logLevel: "error",
        appType: "custom",
        optimizeDeps: {noDiscovery: true, include: []},
        server: {middlewareMode: true, hmr: false, ws: false},
    });
    ({EquipmentDoll} = await vite.ssrLoadModule("/src/EquipmentDoll.tsx"));
    ({InventoryGrid} = await vite.ssrLoadModule("/src/ItemGrid.tsx"));
    ({BankGrid} = await vite.ssrLoadModule("/src/BankGrid.tsx"));
});

after(async () => {
    await vite.close();
    rmSync(cacheDir, {recursive: true, force: true});
});

const html = (c: FunctionComponent<Record<string, unknown>>, props: Record<string, unknown>) =>
    renderToStaticMarkup(createElement(c, props));

/** Each element of `markup` whose class list holds `slot`, by its tag and attributes. */
function slots(markup: string): {tag: string; attrs: Partial<Record<string, string>>}[] {
    return [...markup.matchAll(/<(\w+)((?:\s[\w-]+="[^"]*")*)>/g)]
        .map(([, tag, raw]) => {
            const attrs: Partial<Record<string, string>> = Object.fromEntries(
                [...raw.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, k, v]) => [k, v]),
            );
            return {tag, attrs};
        })
        .filter((e) => (e.attrs.class ?? "").split(" ").includes("slot"));
}

const DEFS = {"1": {name: "Bronze sword"}, "2": {name: "Coins", stackable: true}, "3": {name: "Wooden shield"}};
const WORN = [
    {slot: "weapon", id: 1, amount: 1},
    {slot: "shield", id: 3, amount: 1},
];
const PACK = [
    {id: 2, amount: 50, worn: false, noted: false},
    {id: 1, amount: 1, worn: true, noted: false},
];
const BANK = [
    {slot: 7, id: 3, amount: 4},
    {slot: 2, id: 2, amount: 1000},
];
const NAMES: Partial<Record<string, string>> = {"1": "Bronze sword", "2": "Coins", "3": "Wooden shield"};
const name = (id: number) => NAMES[String(id)] ?? "Item";
const click = () => undefined;

void test("the paper doll's slots name their slot, and are spans without a click", () => {
    const cells = slots(html(EquipmentDoll, {worn: WORN, defs: DEFS}));
    assert.equal(cells.length, 11);
    assert.deepEqual(
        cells.map((c) => c.attrs["data-slot"]),
        ["head", "cape", "amulet", "ammo", "weapon", "body", "shield", "legs", "gloves", "boots", "ring"],
    );
    assert.ok(cells.every((c) => c.tag === "span" && c.attrs.tabindex === undefined));
});

void test("with a click, every slot of the paper doll is a button, worn or empty, its look the same", () => {
    const plain = slots(html(EquipmentDoll, {worn: WORN, defs: DEFS}));
    const cells = slots(html(EquipmentDoll, {worn: WORN, defs: DEFS, onClick: click}));
    assert.ok(cells.every((c) => c.tag === "button"));
    const kept = cells.map(({attrs: {type, ...rest}}) => {
        assert.equal(type, "button");
        return rest;
    });
    assert.deepEqual(
        kept,
        plain.map((c) => c.attrs),
    );
});

void test("an inventory's stacks name their slot, its index; a click makes each a button, the empty ones left be", () => {
    const plain = slots(html(InventoryGrid, {items: PACK, defs: DEFS, slots: 4}));
    assert.deepEqual(
        plain.map((c) => [c.tag, c.attrs["data-slot"]]),
        [
            ["span", "0"],
            ["span", "1"],
            ["span", undefined],
            ["span", undefined],
        ],
    );
    const cells = slots(html(InventoryGrid, {items: PACK, defs: DEFS, slots: 4, onClick: click}));
    assert.deepEqual(
        cells.map((c) => [c.tag, c.attrs["data-slot"], c.attrs.type]),
        [
            ["button", "0", "button"],
            ["button", "1", "button"],
            ["span", undefined, undefined],
            ["span", undefined, undefined],
        ],
    );
});

void test("a bank's stacks name their bank slot, in the grid's order; a click makes each a button", () => {
    const plain = slots(html(BankGrid, {bank: BANK, defs: DEFS, name}));
    const stacks = plain.filter((c) => c.attrs["data-slot"] !== undefined);
    assert.deepEqual(
        stacks.map((c) => [c.tag, c.attrs["data-slot"], c.attrs["data-tip"]]),
        [
            ["span", "2", "Coins 1,000"],
            ["span", "7", "Wooden shield 4"],
        ],
    );
    const cells = slots(html(BankGrid, {bank: BANK, defs: DEFS, name, onClick: click})).filter(
        (c) => c.attrs["data-slot"] !== undefined,
    );
    assert.deepEqual(
        cells.map((c) => [c.tag, c.attrs["data-slot"], c.attrs.type]),
        [
            ["button", "2", "button"],
            ["button", "7", "button"],
        ],
    );
});
