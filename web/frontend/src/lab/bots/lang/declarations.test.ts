import assert from "node:assert/strict";
import {test} from "node:test";
import {codeFiles, narrowed} from "./declarations.ts";

const API = [
    {path: "fastrsc.d.ts", text: "interface Bot {}"},
    {
        path: "defs/items.d.ts",
        text: "interface ItemIds {\n    /** Kimchi only: on Radium, using it stops the bot. */\n    readonly X: 1;\n}",
    },
];
const LIBRARY = {name: "node_modules/@fastrsc/library/index.ts", label: "@fastrsc/library", text: "", tab: true};

void test("the code pane's tabs follow the realm: its API's, then the library's", () => {
    for (const [realm, label] of [
        ["radium", "Radium API"],
        ["kimchi", "Kimchi API"],
    ] as const) {
        const files = codeFiles(API, LIBRARY, realm);
        assert.deepEqual(
            files.filter((f) => f.tab).map((f) => f.label),
            [label, "@fastrsc/library"],
            realm,
        );
        assert.deepEqual(
            files.filter((f) => !f.tab).map((f) => [f.name, f.label]),
            [["defs/items.d.ts", "items.d.ts"]],
        );
    }
});

void test("on Radium, what only Kimchi has is struck through; on Kimchi it is as declared", () => {
    const text = API[1].text;
    assert.match(narrowed(text, "radium"), /\/\*\* @deprecated Kimchi only:/);
    assert.equal(narrowed(text, "kimchi"), text);
    assert.equal(codeFiles(API, LIBRARY, "radium")[2].text, narrowed(text, "radium"));
});
