import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

// The pages' HTML; the components' JSX is eslint's (the viewer's `tooltipsOnly`).
const PAGES = ["src/home/index.html", "src/world/index.html", "src/lab/index.html"];

void test("no page gives an element the browser's title tip", () => {
    for (const page of PAGES) {
        const text = readFileSync(new URL(`../${page}`, import.meta.url), "utf8");
        // An attribute inside a tag, `<title>` the element aside.
        for (const m of text.matchAll(/<[a-zA-Z][^<>]*?\stitle\s*=/g)) {
            assert.fail(`${page}: ${m[0]}`);
        }
    }
});
