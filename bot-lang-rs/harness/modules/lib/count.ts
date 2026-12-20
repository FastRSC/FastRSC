// State of the file's own, per bot.

let n = 0;

export const limit = 3;

export function tally(): Action {
    n += 1;
    return n % limit == 0 ? done(WARNING, "a lap of three") : done();
}

export function laps(): number {
    return n;
}
