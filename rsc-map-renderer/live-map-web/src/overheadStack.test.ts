import {test} from "node:test";
import assert from "node:assert/strict";
import {type Stacked, stackOverheads} from "../../viewer/src/overheadStack.ts";

const LINE_H = 13;

/** The client's loop, as written, with a bound on its passes; null where it never settles. */
function clientStack(items: Stacked[], lineH: number): number[] | null {
    const ys: number[] = [];
    for (let i = 0; i < items.length; i++) {
        const b = items[i];
        let y = b.y;
        let collided = true;
        let passes = 0;
        while (collided) {
            if (++passes > 10_000) return null;
            collided = false;
            for (let j = 0; j < i; j++) {
                const o = {...items[j], y: ys[j]};
                if (
                    o.y - lineH < y + b.height &&
                    y - lineH < o.y + o.height &&
                    o.x + o.halfWidth > b.x - b.halfWidth &&
                    b.x + b.halfWidth > o.x - o.halfWidth &&
                    o.y - b.height - lineH < y
                ) {
                    y = o.y - (lineH + b.height);
                    collided = true;
                }
            }
        }
        ys.push(y);
    }
    return ys;
}

function crowd(n: number, seed: number, spread: number): Stacked[] {
    let s = seed;
    const r = () => (s = (s * 1103515245 + 12345) % 2147483648) / 2147483648;
    return Array.from({length: n}, () => ({
        x: Math.round(r() * spread),
        y: 200 + Math.round(r() * spread),
        halfWidth: 10 + Math.round(r() * 140),
        height: LINE_H * Math.floor(r() * 3),
    }));
}

void test("lines stack where the client's loop stacks them", () => {
    for (let seed = 1; seed < 40; seed++) {
        const items = crowd(120, seed, 200 + seed * 20);
        const want = clientStack(items, LINE_H);
        assert.ok(want);
        stackOverheads(items, LINE_H);
        assert.deepEqual(
            items.map((b) => b.y),
            want,
        );
    }
});

void test("a line pushed to near the top settles, where the client's loop spins for ever", () => {
    const items: Stacked[] = [
        {x: 100, y: 0.15353605694281688, halfWidth: 50, height: 0},
        {x: 100, y: 10, halfWidth: 50, height: 26},
    ];
    assert.equal(
        clientStack(
            items.map((b) => ({...b})),
            LINE_H,
        ),
        null,
    );
    stackOverheads(items, LINE_H);
    assert.ok(items[1].y <= items[0].y - LINE_H - 26 + 1e-9);
});

void test("thousands of lines on one spot stack in a few milliseconds, the ones pushed off the view hidden", () => {
    const items = crowd(5000, 7, 300);
    const t0 = performance.now();
    stackOverheads(items, LINE_H, 0);
    assert.ok(performance.now() - t0 < 200);
    for (const b of items) assert.equal(b.hidden, b.y + b.height + LINE_H <= 0);
    assert.ok(items.some((b) => b.hidden));
});
