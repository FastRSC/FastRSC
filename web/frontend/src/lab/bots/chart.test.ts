import {test} from "node:test";
import assert from "node:assert/strict";
import {
    chartStops,
    HANG_X,
    linkPoints,
    PAUSE_PX,
    timeline,
    YES_Y,
    type ChartBoxes,
    type Rect,
    type Stop,
} from "./chart.ts";
import type {Trace} from "./program.ts";

/** A frame of a trace: its rows' verdicts, the acting one's index. */
const frame = (path: string, verdicts: string[], fired: number | null) => ({
    flow: path || "main",
    path,
    env: {},
    rows: verdicts.map((verdict, i) => ({id: `r${i}`, verdict})),
    done: null,
    fired,
});
const traceOf = (...chain: ReturnType<typeof frame>[]) => ({chain}) as unknown as Trace;

/**
 * A chart as the page lays it out: per frame a lane at `x` with its start dot, an optional Done node, a condition per
 * row 60 px apart just right of the lane with its Then to the right, and the end. Sub-charts named in `shown` only.
 */
function boxes(spines: Record<string, {x: number; y: number; rows: number; done?: boolean}>): ChartBoxes {
    const at = (path: string) => (Object.hasOwn(spines, path) ? spines[path] : null);
    const condY = (s: {y: number; done?: boolean}, i: number) => s.y + 30 + (s.done ? 60 : 0) + 60 * i;
    return {
        start: (p) => {
            const s = at(p);
            return s && {x: s.x - 5, y: s.y, w: 10, h: 10};
        },
        done: (p) => {
            const s = at(p);
            return s?.done ? {x: s.x + 15, y: s.y + 30, w: 200, h: 30} : null;
        },
        cond: (p, id) => {
            const s = at(p);
            const i = Number(id.slice(1));
            return s && i < s.rows ? {x: s.x + 15, y: condY(s, i), w: 200, h: 30} : null;
        },
        then: (p, id) => {
            const s = at(p);
            const i = Number(id.slice(1));
            return s && i < s.rows ? {x: s.x + 240, y: condY(s, i), w: 160, h: 30} : null;
        },
        end: (p) => {
            const s = at(p);
            return s && {x: s.x + 10, y: condY(s, s.rows), w: 100, h: 20};
        },
    };
}

const inside = (s: Stop, r: Rect) => s.x > r.x && s.x < r.x + r.w && s.y > r.y && s.y < r.y + r.h;

void test("chart: the orb rests beside each failed condition and turns right through the one that holds", () => {
    const b = boxes({"": {x: 150, y: 0, rows: 4}});
    const stops = chartStops(traceOf(frame("", ["no", "no", "fires", "below"], 2)), b);
    const last = stops.at(-1);
    assert.deepEqual(last && {x: last.x, y: last.y}, {x: 390, y: 165}, "lands on the Then's left edge");
    assert.equal(stops.filter((s) => s.pause).length, 2, "one rest per failed condition");
    // Rolling never crosses a node: only hops enter one.
    for (const [i, s] of stops.entries()) {
        if (i === 0 || s.jump) continue;
        const prev = stops[i - 1];
        const mid = {x: (s.x + prev.x) / 2, y: (s.y + prev.y) / 2, pause: false};
        for (const id of ["r0", "r1", "r2", "r3"]) {
            const c = b.cond("", id);
            const t = b.then("", id);
            assert.ok(c && t && !inside(mid, c) && !inside(mid, t), `segment ${i} crosses ${id}`);
        }
    }
    // Every rolled segment is straight up and down or straight across.
    for (const [i, s] of stops.entries()) {
        if (i > 0 && !s.jump) assert.ok(s.x === stops[i - 1].x || s.y === stops[i - 1].y, `segment ${i} is diagonal`);
    }
});

void test("chart: with no row holding, the orb runs to the lane's end", () => {
    const stops = chartStops(traceOf(frame("", ["no", "cant"], null)), boxes({"": {x: 150, y: 0, rows: 2}}));
    const last = stops.at(-1);
    assert.deepEqual(last && {x: last.x, y: last.y}, {x: 160, y: 160});
    assert.equal(stops.filter((s) => s.pause).length, 1, "a Then that can't is no rest: its When held");
});

void test("chart: a shown sub-chart is entered down the link, past its Done when, to the row that acts", () => {
    const chain = [frame("", ["no", "fires"], 1), frame("/r1", ["no", "fires"], 1)];
    const shown = boxes({"": {x: 150, y: 0, rows: 2}, "/r1": {x: 400, y: 200, rows: 2, done: true}});
    const stops = chartStops(traceOf(...chain), shown);
    const last = stops.at(-1);
    assert.deepEqual(last && {x: last.x, y: last.y}, {x: 640, y: 365}, "lands on the sub-chart's acting Then");
    assert.equal(stops.filter((s) => s.pause).length, 3, "main's row 0, the Done when, the sub-chart's row 0");
    assert.ok(
        stops.some((s) => s.x === 400 && s.y === 205),
        "reaches the sub-chart's start dot",
    );
    // Not shown: the orb stops at the workflow's node.
    const hidden = chartStops(traceOf(...chain), boxes({"": {x: 150, y: 0, rows: 2}}));
    const end = hidden.at(-1);
    assert.deepEqual(end && {x: end.x, y: end.y}, {x: 390, y: 105});
});

void test("chart: the link to a sub-chart drops straight when the node spans the start, else turns", () => {
    const then = {x: 100, y: 0, w: 200, h: 30};
    assert.deepEqual(linkPoints(then, {x: 145, y: 100, w: 10, h: 10}), [
        {x: 150, y: 30},
        {x: 150, y: 92},
        {x: 150, y: 100},
    ]);
    assert.deepEqual(linkPoints(then, {x: 20, y: 100, w: 10, h: 10}), [
        {x: 108, y: 30},
        {x: 108, y: 92},
        {x: 25, y: 92},
        {x: 25, y: 100},
    ]);
});

void test("chart: the timeline holds on pauses, takes no time on hops, and ends at 1", () => {
    const stops: Stop[] = [
        {x: 0, y: 0, pause: false},
        {x: 0, y: 100, pause: true},
        {x: 0, y: 130, pause: false, jump: true},
        {x: 0, y: 230, pause: false},
    ];
    const {total, at} = timeline(stops);
    assert.equal(total, 230, "the drawn path counts the hop");
    const weight = 200 + PAUSE_PX;
    assert.deepEqual(
        at.map((a) => a.arrive),
        [0, 100 / weight, (100 + PAUSE_PX) / weight, 1],
    );
    assert.equal(at[1].leave, (100 + PAUSE_PX) / weight, "the pause holds");
    assert.equal(at[2].arrive, at[1].leave, "the hop is instant");
    assert.deepEqual(
        at.map((a) => a.run),
        [0, 100, 130, 230],
    );
});

void test("chart: on a narrow chart the orb goes through the condition, out of its lower edge and onto the Then under it", () => {
    const wide = boxes({"": {x: 150, y: 0, rows: 2}});
    // The Then 4 px under its condition, indented 16 px.
    const b: ChartBoxes = {
        ...wide,
        then: (p, id) => {
            const c = wide.cond(p, id);
            return c && {x: c.x + 16, y: c.y + c.h + 4, w: 120, h: 24};
        },
    };
    const stops = chartStops(traceOf(frame("", ["no", "fires"], 1)), b);
    const t = b.then("", "r1");
    const c = b.cond("", "r1");
    assert.ok(t && c);
    const last = stops.at(-1);
    assert.deepEqual(last && {x: last.x, y: last.y}, {x: t.x, y: t.y + YES_Y}, "lands on the Then's left edge");
    const [turn] = stops.slice(-2);
    assert.deepEqual({x: turn.x, y: turn.y}, {x: t.x - HANG_X, y: t.y + YES_Y}, "turns right onto the Then");
    // Nothing rolls across the condition's node: it is hopped from its left edge to its lower one.
    for (const [i, s] of stops.entries()) {
        if (i === 0 || s.jump) continue;
        const prev = stops[i - 1];
        const mid = {x: (s.x + prev.x) / 2, y: (s.y + prev.y) / 2, pause: false};
        assert.ok(!inside(mid, c), `segment ${i} crosses the condition`);
    }
});
