// Lists, Sets and Maps changed in place: each one object wherever it is held, from tick to tick; what a change
// returns, a for…of over what it changes, and the faults of a change.

let log: number[] = [];
const same = log;
let seen = new Set<string>();
let counts = new Map<string, number>();
let ring: unknown[] = [];
let n = 0;

function tally(key: string): number {
    const was = counts.get(key) ?? 0;
    counts.set(key, was + 1);
    return was;
}

export function onTick(): Action {
    n += 1;
    log.push(n);
    if (log.length > 6) log.shift();
    const where = `${bot.x},${bot.y}`;
    const fresh = !seen.has(where);
    seen.add(where);
    if (seen.size > 5) seen.delete([...seen][0]);
    const was = tally(n % 3 == 0 ? "three" : "other");
    const local = [n];
    local.unshift(0);
    local[3] = local.length;
    local[0] += 1;
    const walked: number[] = [];
    for (const x of local) {
        if (walked.length < 6) walked.push(x ?? -1);
    }
    const order: string[] = [];
    for (const k of seen) {
        order.push(k);
        if (order.length == 1) seen.add(`${where}!`);
    }
    for (const e of counts) {
        if (e[1] > 3) counts.delete(e[0]);
    }
    if (n % 10 == 0) {
        counts.clear();
        ring = [];
        ring.push(ring);
    }
    const popped = [log.pop(), log.pop()];
    log.push(popped[1] ?? 0, popped[0] ?? 0);
    const words = `${log} ${same == log} ${fresh} ${was} ${local} ${walked} ${order.length} ${seen.size} ${counts.size}`;
    if (n % 7 == 0) {
        const bad = [1];
        bad[-1] = 2;
    }
    if (n % 11 == 0) return bot.stop(`${ring}`);
    return n % 2 == 0 ? done(WARNING, words) : done();
}
