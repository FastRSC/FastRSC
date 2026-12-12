import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {labSprites} from "./looks.ts";

void test("lab-sprites.json, the sheet a realm bake makes for the lab, lists what the lab draws", () => {
    const listed = JSON.parse(readFileSync(new URL("./lab-sprites.json", import.meta.url), "utf8")) as unknown;
    const drawn = Object.fromEntries(
        Object.entries(labSprites()).map(([k, ids]) => [k, [...new Set(ids)].sort((a, b) => a - b)]),
    );
    assert.deepEqual(listed, drawn, "lab-sprites.json is out of date: write labSprites() into it, sorted");
});
