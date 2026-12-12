// Numbers as JavaScript writes them, text, lists and what a template makes of each.

import {bot, done, idle, stop, walk, WARNING, type Action} from "@fastrsc/bot";

let i = 0;
let text = "";
let sum = 0;
let nan = 0;
let same = 1;
let held = done();
const nums = [
    0,
    -0,
    1,
    -1,
    0.1 + 0.2,
    1 / 3,
    -2 / 3,
    1e21,
    1e-7,
    123456789012345680000,
    5e-324,
    1.7976931348623157e308,
    1e300 * 1e10,
    -1 / 0,
    0 / 0,
    255 / 256,
    100,
    1e20,
    123e-20,
    0.000001,
    4.35,
    -1e-7,
    2.5,
    -2.5,
    -0.5,
    0.49999999999999994,
    7 % -3,
    -7 % 3,
    5.5 % 2,
    Infinity - Infinity,
];
const words = ["", "a", "Ab", "é", "日本", "😀x", 'q"uote', "back\\slash", "line\nbreak", "tab\t", "\u0001", " "];

export function onTick(): Action {
    const n = nums[i % nums.length];
    const w = words[i % words.length];
    i += 1;
    text = `${n}|${w}|${nums.length}|${[1, [2, "a"], [], [[]]]}|${n / 7}|${n * 3}|${-n}|${+n}`;
    text = text + n + w + true + (n + 1) + (w + n);
    sum += n;
    nan = 0 / 0;
    same = 1;
    held = i % 5 == 0 ? walk(i, n) : done();
    const m = [Math.min(n, 3), Math.max(n, -3), Math.abs(n), Math.floor(n), Math.ceil(n), Math.round(n), Math.sqrt(n)];
    const m2 = [
        Math.min(1, 2, 0 / 0),
        Math.max(-1, -Infinity),
        Math.min(0, -0),
        Math.max(-0, 0),
        Math.round(-0.4),
        Math.floor(-0),
    ];
    const s = [w.length, w.includes("a"), w.indexOf("b"), w.indexOf(""), w.includes(""), w < "b", w >= "Ab", w == "a"];
    const l = [
        nums.at(-1),
        nums.at(1.9),
        nums.at(-1.5),
        nums.at(100),
        nums[1.5],
        nums[-1],
        nums[-0],
        nums.indexOf(0 / 0),
    ];
    const l2 = [nums.includes(0 / 0), nums.indexOf(-0), nums.includes(-0), words.indexOf("é"), [n, w].includes(w)];
    const all = `${m}~${m2}~${s}~${l}~${l2}`;
    if (i % 7 == 0) return done(WARNING, all);
    if (i % 7 == 1) return stop(`${text}~${all}`);
    if (i % 7 == 2) return done(WARNING, `${n}` + bot.x);
    if (i % 7 == 3) return held ?? idle();
    if (i % 7 == 4) return done(WARNING, [n, w, [n, [w]]]);
    if (n > 3 && w != "") return done(WARNING, n);
    return i % 7 == 5 ? done(all) : done();
}
