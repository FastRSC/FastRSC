import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {join} from "node:path";
import {test} from "node:test";

// Every stylesheet and component of the page and the viewer.
function sources(ext: string): {path: string; text: string}[] {
    const out: {path: string; text: string}[] = [];
    for (const root of ["src", "../viewer/src"]) {
        const walk = (dir: string) => {
            for (const e of readdirSync(dir, {withFileTypes: true})) {
                const p = join(dir, e.name);
                if (e.isDirectory()) walk(p);
                else if (p.endsWith(ext) && !p.endsWith(".test.ts")) out.push({path: p, text: readFileSync(p, "utf8")});
            }
        };
        walk(root);
    }
    return out;
}

void test("the copy cursor is worn only by the copyable class", () => {
    for (const {path, text} of sources(".css")) {
        for (const m of text.matchAll(/([^{}]+)\{[^}]*cursor:\s*copy[^}]*\}/g)) {
            for (const sel of m[1].split(",").map((s) => s.replace(/\/\*[\s\S]*?\*\//g, "").trim())) {
                assert.match(sel, /\.copyable$/, `${path}: ${sel} wears the copy cursor`);
            }
        }
    }
});

void test("every element that wears the copy cursor copies on a click", () => {
    let seen = 0;
    for (const {path, text} of sources(".tsx")) {
        // Each JSX opening tag naming the copyable class, or the copy cursor inline.
        for (const m of text.matchAll(
            /<[a-zA-Z](?:=>|[^<>])*?(?:className="[^"]*\bcopyable\b[^"]*"|cursor: "copy")(?:=>|[^<>])*?(?<!=)>/g,
        )) {
            seen++;
            assert.match(m[0], /onClick=\{[^}]*copyWithFlash\(/, `${path}: ${m[0].slice(0, 120)}`);
        }
    }
    assert.ok(seen > 0, "the copyable elements are found");
});
