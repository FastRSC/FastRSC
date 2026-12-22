// A snapshot as the page keeps it: each part the same as the last snapshot's is the last one's own object, so what draws
// it can tell, by identity, that it has nothing new to draw.
import type {LabCharacter, Snapshot} from "./protocol.ts";

/** Whether `a` and `b`, plain data as a message carries it, hold the same. */
export function same(a: unknown, b: unknown): boolean {
    if (a === b) return true;
    if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
    if (Array.isArray(a)) {
        if (!Array.isArray(b) || a.length !== b.length) return false;
        for (let i = 0; i < a.length; i++) if (!same(a[i], b[i])) return false;
        return true;
    }
    if (Array.isArray(b)) return false;
    const ka = Object.keys(a);
    if (ka.length !== Object.keys(b).length) return false;
    for (const k of ka) {
        if (!Object.hasOwn(b, k) || !same((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]))
            return false;
    }
    return true;
}

/** `next`, or `last` where it holds the same. */
const kept = <T>(last: T, next: T): T => (same(last, next) ? last : next);

/** `next`'s items, each the one of `last` with its key that holds the same; `last` itself where all are. */
function keptItems<T>(last: readonly T[], next: readonly T[], key: (t: T) => unknown): readonly T[] {
    const before = new Map(last.map((t) => [key(t), t]));
    let all = last.length === next.length;
    const out = next.map((t, i) => {
        const was = before.get(key(t));
        const k = was !== undefined && same(was, t) ? was : t;
        if (k !== last[i]) all = false;
        return k;
    });
    return all ? last : out;
}

function keptCharacter(last: LabCharacter | null, next: LabCharacter | null): LabCharacter | null {
    if (last === null || next === null) return next;
    const c: LabCharacter = {
        ...next,
        inventory: kept(last.inventory, next.inventory),
        bank: kept(last.bank, next.bank),
        equipment: kept(last.equipment, next.equipment),
        skills: kept(last.skills, next.skills),
        quests: kept(last.quests, next.quests),
        cache: kept(last.cache, next.cache),
    };
    return same(last, c) ? last : c;
}

/** `next` with each of its parts that holds the same as `last`'s that part of `last`, `last`'s run's. */
export function steadied(last: Snapshot | null, next: Snapshot): Snapshot {
    if (last?.seed !== next.seed || last.realm !== next.realm) return next;
    return {
        ...next,
        respawns: kept(last.respawns, next.respawns),
        held: kept(last.held, next.held),
        screens: kept(last.screens, next.screens),
        character: keptCharacter(last.character, next.character),
        answers: next.answers.length === 0 && last.answers.length === 0 ? last.answers : next.answers,
        log: keptItems(last.log, next.log, (l) => l.n) as Snapshot["log"],
        evals: kept(last.evals, next.evals),
        slots: kept(last.slots, next.slots),
        uses: keptItems(last.uses, next.uses, (u) => u.tick) as Snapshot["uses"],
        run: kept(last.run, next.run),
        runSource: next.runSource,
        state: kept(last.state, next.state),
    };
}
