import assert from "node:assert/strict";
import {test} from "node:test";
import {
    LOG_KEPT,
    cutValue,
    lineText,
    logWith,
    parseTemplate,
    valueText,
    type Md,
    type NoteEntry,
    type NoteLine,
} from "./notes.ts";
import {NOTHING_WATCHED, statusShown, watchEvent} from "./logic.ts";

/** A parse's text as the page would show it, `values` in their places, each style marked as markdown writes it. */
function shown(nodes: readonly Md[], values: readonly string[]): string {
    return nodes
        .map((n) => {
            switch (n.k) {
                case "text":
                    return n.s;
                case "hole":
                    return values[n.i];
                case "br":
                    return "\n";
                case "b":
                    return `<b>${shown(n.c, values)}</b>`;
                case "i":
                    return `<i>${shown(n.c, values)}</i>`;
                case "s":
                    return `<s>${shown(n.c, values)}</s>`;
                case "code":
                    return `<code>${shown(n.c, values)}</code>`;
                case "ul":
                    return n.items.map((i) => `[${shown(i, values)}]`).join("");
            }
        })
        .join("");
}

void test("a template's line put together: its fixed parts and its values, numbers with the site's separators", () => {
    const templates = [["Killed ", " goblins at ", ""]];
    const line: NoteLine = {t: 0, v: [12345, {def: "npc", id: 4, name: "Goblin"}]};
    assert.equal(lineText(line, templates), "Killed 12,345 goblins at Goblin");
    assert.equal(lineText({text: "whole"}, null), "whole");
    assert.equal(lineText({parts: ["a ", "!"], v: [1.5]}, null), "a 1.5!");
    assert.equal(lineText({t: 3, v: [7]}, templates), "7", "a template not yet come: its values alone");
    assert.equal(valueText({def: "item", id: 10}), "item 10", "a def with no name known");
    assert.equal(valueText(true), "true");
});

void test("markdown is the fixed text's: a value's stars stay text", () => {
    const parsed = parseTemplate(["Killed **", "** *goblins*, ~~none~~ `code`"], true);
    assert.equal(shown(parsed, ["*5*"]), "Killed <b>*5*</b> <i>goblins</i>, <s>none</s> <code>code</code>");
    assert.equal(
        shown(parseTemplate(["Killed **", "**"], false), ["3"]),
        "Killed **3**",
        "markdown off: text as written",
    );
    assert.equal(shown(parseTemplate(["2 * 3 * 4"], true), []), "2 * 3 * 4", "a star beside spaces is text");
    assert.equal(shown(parseTemplate(["\\*not\\*"], true), []), "*not*");
});

void test("lists: a run of items one list, other lines broken", () => {
    const parsed = parseTemplate(["Doing:\n- walk to ", "\n- **fight**\nthen bank"], true);
    assert.equal(
        shown(parsed, ["Lumbridge"]),
        "Doing:[walk to Lumbridge][<b>fight</b>]then bank",
        "a list a block: no break after",
    );
});

void test("never HTML: tags, links and images are text", () => {
    const parsed = parseTemplate(['<img src=x onerror="alert(1)"> [link](http://x) ![i](y) <b>', "</b>"], true);
    for (const n of parsed) assert.ok(["text", "hole", "br"].includes(n.k), `only text: ${JSON.stringify(n)}`);
    assert.equal(shown(parsed, ["v"]), '<img src=x onerror="alert(1)"> [link](http://x) ![i](y) <b>v</b>');
});

void test("a text value cut at 80 characters, ending in an ellipsis", () => {
    assert.equal(cutValue("a".repeat(80)), "a".repeat(80));
    const cut = cutValue("b".repeat(81));
    assert.equal(Array.from(cut).length, 80);
    assert.ok(cut.endsWith("…"));
    assert.equal(valueText("😀".repeat(90)).length, 79 * 2 + 1, "by characters, a pair a character");
});

void test("the log keeps its last 50 entries, whole or added", () => {
    const e = (tick: number): NoteEntry => ({tick, md: true, line: {text: `${tick}`}});
    let log = logWith([], true, [e(1), e(2)]);
    log = logWith(
        log,
        false,
        Array.from({length: 60}, (_, i) => e(i + 3)),
    );
    assert.equal(log.length, LOG_KEPT);
    assert.equal(log.at(-1)?.tick, 62);
    assert.deepEqual(logWith(log, true, [e(100)]), [e(100)], "whole: the engine's ring as it is");
});

void test("a watch's events carry the status, the log and the templates; a full one keeps the status", () => {
    let w = watchEvent(NOTHING_WATCHED, {
        full: true,
        status: {md: true, lines: [{t: 0, v: [1]}]},
        log: {whole: true, entries: [{tick: 5, md: true, line: {t: 0, v: [1]}}]},
        templates: [["n ", ""]],
    });
    assert.equal(w.status?.lines.length, 1);
    w = watchEvent(w, {log: {whole: false, entries: [{tick: 6, md: false, line: {text: "x"}}]}});
    assert.deepEqual(
        w.log.map((x) => x.tick),
        [5, 6],
    );
    assert.deepEqual(w.templates, [["n ", ""]]);
    w = watchEvent(w, {status: null});
    assert.equal(w.status, null, "a status taken away");
});

void test("a row's status: live while it runs, the last one it stopped with after", () => {
    const live = {status: {md: true, lines: [{text: "live"}]}, templates: null};
    const last = JSON.stringify({md: true, lines: [{parts: ["Done ", ""], v: [2]}]});
    assert.equal(statusShown({state: "running", lastStatus: last}, live)?.status.lines[0], live.status.lines[0]);
    assert.equal(statusShown({state: "running", lastStatus: last}, null), null);
    assert.deepEqual(statusShown({state: "stopped", lastStatus: last}, live)?.status.lines[0], {
        parts: ["Done ", ""],
        v: [2],
    });
    assert.equal(statusShown({state: "stopped", lastStatus: null}, live), null);
});
