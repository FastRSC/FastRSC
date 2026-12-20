// A fault a tick, in turn: each message at its code, after the marks and work that came before it.

import {lowHP} from "@fastrsc/library";

let turn = 0;
const nums = [1, 2, 3];
// Values of types the compiler's checker cannot tell, so that what TypeScript refuses of them reaches the runtime.
function either<T>(v: T): T | number {
    return v;
}
const word = either("abc");
const yes = either(true);
const five = either(5);

function deep(n: number): number {
    return n > 1000 ? n : deep(n + 1);
}

function noAction(): Action {
    if (bot.x < -100) return done();
}

export function onTick(): Action {
    const k = turn % 28;
    turn += 1;
    switch (k) {
        case 0:
            return nums.x > 1 ? done() : idle();
        case 1:
            return word.distance > 1 ? done() : idle();
        case 2:
            return five.x > 1 ? done() : idle();
        case 3:
            return -word > 1 ? done() : idle();
        case 4:
            return word * 2 > 1 ? done() : idle();
        case 5:
            return yes < 1 ? done() : idle();
        case 6:
            for (const x of five) turn += x;
            return done();
        case 7:
            return [...five].length > 0 ? done() : idle();
        case 8:
            return five[0] == 1 ? done() : idle();
        case 9:
            return nums["a"] == 1 ? done() : idle();
        case 10:
            return deep(0) > 0 ? done() : idle();
        case 11:
            while (five > 0) turn += 0;
            return done();
        case 12:
            return five;
        case 13:
            return ["a", bot.walk(1, 1), [five]];
        case 14:
            return [idle(), bot.walk(1, 1), idle(), bot.walk(2, 2), bot.walk(3, 3), bot.walk(4, 4), idle()];
        case 15:
            return [idle(), bot.walk(1, 1), bot.walk(2, 2), bot.walk(3, 3), bot.walk(4, 4), bot.walk(5, 5)];
        case 16:
            if (lowHP()) turn += 0;
            break;
        case 17:
            return nums.at("a") == 1 ? done() : idle();
        case 18: {
            let t = either("a");
            t -= 1;
            return done();
        }
        case 19:
            return Math.floor(word) > 0 ? done() : idle();
        case 20:
            return noAction() ?? idle();
        case 21:
            return word.at(0) == "a" ? done() : idle();
        case 22:
            return bot.inventory.at(100).x > 0 ? done() : idle();
        case 23:
            return [];
        case 24:
            return word < 3 ? done() : idle();
        case 25: {
            let j = 0;
            while (j < turn % 17) j += 1;
            while (five > 0) {
                const l = [1, 2, 3, 4, 5, 6, 7];
            }
            return done();
        }
        case 26:
            while (five > 0) {
                const l = [turn, [1, 2], "a", [...nums, 4]];
            }
            return done();
        default:
            return done(WARNING, `turn ${k}`);
    }
}
