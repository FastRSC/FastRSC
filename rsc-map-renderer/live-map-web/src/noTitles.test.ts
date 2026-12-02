import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

// The pages' HTML, the markup their scripts build included; the components' JSX is eslint's (`tooltipsOnly`).
const PAGES = ["index.html", "../viewer/index.html", "../map2d/web/index.html"];

void test("no page gives an element the browser's title tip", () => {
    for (const page of PAGES) {
        const text = readFileSync(page, "utf8");
        // An attribute inside a tag, `<title>` the element aside.
        for (const m of text.matchAll(/<[a-zA-Z][^<>]*?\stitle\s*=/g)) {
            assert.fail(`${page}: ${m[0]}`);
        }
    }
});
