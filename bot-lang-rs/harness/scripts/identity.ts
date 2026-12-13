// What is the same as what: lists, things seen and commands are each their own, a def is the same def however it is
// named; switch, loops, break and continue.

let kept = [1];
let keptCmd = idle();
let seen = bot.nearestNpc([NpcId.BANKER]);
let n = 0;
let trail = "";
const startX = bot.x;
const greeting = idle();

function pick(k: number): string {
    switch (k % 6) {
        case 0:
            return "zero";
        default:
            trail = `${trail}d`;
        case 1:
            trail = `${trail}1`;
        case 2: {
            trail = `${trail}2`;
            break;
        }
        case 3:
            return "three";
    }
    return "fell";
}

export function onTick(): Action {
    n += 1;
    trail = "";
    const a = [1];
    const b = a;
    const c = idle();
    const npc = bot.nearestNpc([NpcId.BANKER]);
    const again = bot.nearestNpc([NpcId.BANKER]);
    const same = [a == b, a == [1], kept == kept, c == c, c == idle(), npc == again, npc == npc, seen == npc];
    const inList = [[a, c].includes(a), [a, c].indexOf(c), [npc].includes(again), [kept].indexOf(kept)];
    const defs = [
        npc?.def == again?.def,
        npc?.def == NpcId.BANKER,
        NpcDef.byId(NpcId.BANKER.id) == NpcId.BANKER,
        NpcDef.byId(n % 3) == NpcDef.byId(n % 3),
        npc ? [NpcId.BANKER, NpcId.BOB].indexOf(npc.def) : -2,
        !NpcId.BOB,
        `${NpcId.BOB}`,
    ];
    if (n % 3 == 0) kept = [...kept, n];
    if (n % 4 == 0) keptCmd = bot.walk(n, startX);
    if (n % 5 == 0) seen = npc;
    let loops = 0;
    for (const x of [1, 2, 3, 4, 5, 6]) {
        if (x == 2) continue;
        let j = 0;
        while (j < x) {
            j += 1;
            if (j == 3) break;
            loops += j;
        }
        if (x == 5) break;
    }
    const words = `${pick(n)}${pick(n + 1)}${pick(n + 2)}${pick(n + 3)}`;
    const truth = [!"", !"a", !0, !(0 / 0), ![], !npc, !c, !kept.at(99), kept.at(99) ?? 1, kept.at(0) ?? 2];
    switch (bot.messages.at(-1) ?? "") {
        case "Certainly, sir":
            return [idle(), idle()];
        case "":
            break;
    }
    switch (`${same}|${inList}|${defs}|${loops}|${words}|${trail}|${truth}|${kept.length}`) {
        default:
            if (n % 2 == 0) return n % 8 == 0 ? keptCmd : n % 6 == 0 ? greeting : c;
    }
    if (n % 9 == 0) return bot.stop(`${kept}`);
    return n % 7 == 0 ? done(WARNING, `${kept == kept}`) : done();
}
