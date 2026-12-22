// What woke a bot's script in a tick: the reads of its last run the skip gate watched (runner.rs `Ran::wake`), which
// of them changed, and what the run that followed read of each. A tick the gate skipped changed none of them.
import {
    WAKE_ASKED_SAME,
    WAKE_CHANGED,
    type Elem,
    type GateRead,
    type GateReads,
    type ReadHandle,
    type Wake,
} from "../lang/trace.ts";
import type {Site} from "../lang/value.ts";
import type {Report} from "./engine.ts";

/** A tick's wake: the reads the gate checked (the last run's, none before the first), and the run's own. */
export interface TickWake {
    checked: GateReads | null;
    /** The indices in `checked.reads` that changed in the tick. */
    changed: number[];
    /**
     * Of those, the ones whose call the gate asked again and was answered the same; and those that woke the script, all
     * that changed where the gate asked none again.
     */
    same?: number[];
    woke?: number[];
    /** The input of each read that changed, now, by its index in `checked.reads`. */
    moved: Map<number, Elem[]>;
    /** The script's run's reads; null for a tick it did not run in. */
    then: GateReads | null;
    /** For a tick woken by "variables": what the run before changed of them. */
    vars?: Diff;
}

/** A reason a tick ran its script: a read's (`site` its place), or the engine's own ("start", "variables"). */
export interface Woke {
    label: string;
    site: Site | null;
}

/**
 * A tick of a bot's as the lab keeps it: why the script ran, null when nothing it read changed; `out` for one sat out
 * for want of CPU; `same` for one skipped with reads that changed, each asked again and answered the same; the reasons
 * it ran, and how many reads its run made that the gate watches.
 */
export interface Eval {
    tick: number;
    why: string | null;
    out?: true;
    same?: true;
    woke?: Woke[];
    reads?: number;
}

/** A tick's wake as the engine wrote it, `checked` the reads in force before it, their handles named from `r`'s view. */
export function tickWake(w: Wake, checked: GateReads | null, r: Report): TickWake {
    if (w.reads !== null) for (const read of w.reads.reads) named(read, r);
    const changed: number[] = [];
    const same: number[] = [];
    const woke: number[] = [];
    w.changed.forEach((c, i) => {
        if (c) changed.push(i);
        if (w.gate[i] === WAKE_ASKED_SAME) same.push(i);
        if (w.gate[i] === WAKE_CHANGED) woke.push(i);
    });
    return {checked, changed, same, woke, moved: w.moved, then: w.reads};
}

/** A read's handles given what the bot saw of them: an NPC's def, a player's name, a slot's item. */
function named(read: GateRead, r: Report): void {
    for (const h of [read.of, read.got, ...(read.parts ?? []).map((e) => e.got)]) if (h !== null) nameHandle(h, r);
}

function nameHandle(h: ReadHandle, r: Report): void {
    switch (h.kind) {
        case "npc": {
            const n = r.view?.npcs.find((x) => x[0] === h.id);
            if (n) h.def = n[1];
            break;
        }
        case "player": {
            const p = r.view?.players.find((x) => x[0] === h.id);
            if (p) h.name = p[1];
            break;
        }
        case "ground":
            h.def = h.id % 65536;
            break;
        case "slot": {
            const s = r.inventory.at(h.id);
            if (s) h.def = s[0];
            break;
        }
        case "worn": {
            const s = r.worn.find((x) => x[0] === h.id);
            if (s) h.def = s[1];
            break;
        }
    }
}

/** A read in words, of no one handle: "bot.x", "npc.x", "attack", "bot.cpu.remaining(50)". */
export function readLabel(read: GateRead): string {
    if (read.k === "command") return read.name;
    if (read.k === "cpu") return `bot.${read.name}`;
    return `${read.of?.kind ?? "bot"}.${read.name}`;
}

/** Why tick `why` ran, given its wake: the reads that changed, or the engine's reason; none for a tick skipped. */
export function wokeBy(why: string | null, wake: TickWake | null): Woke[] {
    if (why === null) return [];
    const reads = wake?.checked;
    const woke = wake?.woke ?? wake?.changed ?? [];
    if (reads && !reads.blind && woke.length > 0 && ENGINE_REASONS.every((r) => r !== why)) {
        const out: Woke[] = [];
        for (const i of woke) {
            const read = reads.reads[i];
            const label = readLabel(read);
            if (!out.some((o) => o.label === label && sameSite(o.site, read.site))) out.push({label, site: read.site});
        }
        return out;
    }
    return [{label: why, site: null}];
}

/** The reasons the engine gives for a run of no read's (runner.rs `Ran::why`). */
const ENGINE_REASONS = [
    "start",
    "edited",
    "logged in",
    "variables",
    "every tick",
    "shared memory",
    "too many reads",
    "out of CPU asking again",
];

/** The reason a tick the gate skipped gives: its reads that changed asked again and answered the same. */
export const ASKED_SAME = "asked again: same";

/** The engine's reason tick `why` ran for, no read's ("start", "variables"); ASKED_SAME for one skipped so; else null. */
export function tickReason(why: string | null, wake: TickWake | null): string | null {
    return wokeBy(why, wake).find((w) => w.site === null)?.label ?? (skippedSame(why, wake) ? ASKED_SAME : null);
}

/**
 * A badge's place in the wake strip, kept for the rest of the run once a tick showed it: a read's, by its kind, the
 * kind of handle it was of, its name and its place, whatever the handle; or an engine reason's.
 */
export interface WakeSlot {
    key: string;
    label: string;
}

export function slotOf(b: Badge): WakeSlot {
    const r = b.read;
    return {
        key: `${r.k}:${r.of?.kind ?? ""}.${r.name}@${String(r.site.file)}:${String(r.site.at)}`,
        label: readLabel(r),
    };
}

export function reasonSlot(label: string): WakeSlot {
    return {key: `reason:${label}`, label};
}

/** A tick's slots: its reason's, then its badges'. */
export function tickSlots(why: string | null, wake: TickWake | null): WakeSlot[] {
    const reason = tickReason(why, wake);
    return [...(reason === null ? [] : [reasonSlot(reason)]), ...(wake ? badges(wake).map(slotOf) : [])];
}

/** `slots` with those of `add` it lacks after it, in their order; `slots` itself where it lacks none. */
export function withSlots(slots: readonly WakeSlot[], add: readonly WakeSlot[]): readonly WakeSlot[] {
    let out: WakeSlot[] | null = null;
    for (const a of add) {
        if (slots.some((x) => x.key === a.key) || out?.some((x) => x.key === a.key)) continue;
        out ??= [...slots];
        out.push(a);
    }
    return out ?? slots;
}

/** Whether tick `why` was skipped with reads that changed, each asked again and answered the same. */
export function skippedSame(why: string | null, wake: TickWake | null): boolean {
    return why === null && (wake?.same?.length ?? 0) > 0;
}

export function sameSite(a: Site | null, b: Site | null): boolean {
    return a === b || (a !== null && b !== null && a.at === b.at && a.end === b.end && a.file === b.file);
}

/** How many of the ticks each reason woke the script in, the most first. */
export function wokeCounts(ticks: readonly {woke?: Woke[]}[]): (Woke & {ticks: number})[] {
    const out: (Woke & {ticks: number})[] = [];
    for (const t of ticks) {
        for (const w of t.woke ?? []) {
            const o = out.find((x) => x.label === w.label && sameSite(x.site, w.site));
            if (o) o.ticks++;
            else out.push({...w, ticks: 1});
        }
    }
    return out.sort((a, b) => b.ticks - a.ticks);
}

/**
 * The gate's reads grouped as badges show them: those one call read (the same fact or command, of the same handle, at
 * the same place) as one, changed when any of them did; each with its answer then and in the run that followed.
 */
export interface Badge {
    read: GateRead;
    /** How many reads it stands for. */
    n: number;
    changed: boolean;
    /** Its reads that changed were each asked again by the gate, and answered the same. */
    same: boolean;
    /** The answer the run that followed read of it, where it ran and read it again. */
    now: string | null;
    nowGot: ReadHandle | null;
    nowParts: Elem[] | null;
    /** What changed in the inputs of its reads that changed. */
    moved: Diff;
}

export function badges(wake: TickWake): Badge[] {
    const reads = wake.checked?.reads ?? [];
    const changed = new Set(wake.changed);
    const asked = new Set(wake.same ?? []);
    const then = new Map<string, GateRead>();
    for (const r of wake.then?.reads ?? []) then.set(r.key, r);
    const out: Badge[] = [];
    reads.forEach((read, i) => {
        const same = out.find(
            (b) =>
                b.read.k === read.k &&
                b.read.name === read.name &&
                sameHandle(b.read.of, read.of) &&
                sameSite(b.read.site, read.site),
        );
        const after = wake.then ? then.get(read.key) : undefined;
        const now = wake.moved.get(i);
        const moved = now ? diffParts(read.input, now) : {changes: [], of: 0};
        if (same) {
            same.n++;
            if (changed.has(i)) same.same = (same.same || !same.changed) && asked.has(i);
            same.changed ||= changed.has(i);
            same.moved = {changes: [...same.moved.changes, ...moved.changes], of: same.moved.of + moved.of};
            return;
        }
        out.push({
            read,
            n: 1,
            changed: changed.has(i),
            same: asked.has(i),
            now: after ? after.value : null,
            nowGot: after ? after.got : null,
            nowParts: after ? after.parts : null,
            moved,
        });
    });
    return out;
}

/** The variables a run changed, from the bot's state before it to after (engine `state`): each by its name. */
export function wroteVars(was: Readonly<Record<string, string>>, now: Readonly<Record<string, string>>): Diff {
    const parts = (state: Readonly<Record<string, string>>): Elem[] =>
        Object.entries(state).map(([k, value]) => ({name: k.slice(k.lastIndexOf("#") + 1), value, got: null}));
    return diffParts(parts(was), parts(now));
}

/** A part that changed: as it was and as it is, null where it was not there. */
export interface PartChange {
    was: Elem | null;
    now: Elem | null;
}

/** The parts that changed of `of` there were, then and now together. */
export interface Diff {
    changes: PartChange[];
    of: number;
}

/**
 * What changed between two lists of parts: a named part's value, a part there in one alone. Parts are matched by name,
 * or where they have none by what they are; the same twice over, by their order.
 */
export function diffParts(was: readonly Elem[], now: readonly Elem[]): Diff {
    const keyed = (parts: readonly Elem[]) => {
        const seen = new Map<string, number>();
        const out = new Map<string, Elem>();
        for (const e of parts) {
            const id = e.name !== "" ? `n${e.name}` : e.got ? `h${e.got.kind}:${String(e.got.id)}` : `v${e.value}`;
            const n = seen.get(id) ?? 0;
            seen.set(id, n + 1);
            out.set(`${id}#${String(n)}`, e);
        }
        return out;
    };
    const then = keyed(was);
    const after = keyed(now);
    const changes: PartChange[] = [];
    for (const [k, e] of then) {
        const n = after.get(k);
        if (!n) changes.push({was: e, now: null});
        else if (n.value !== e.value || !sameHandle(n.got, e.got)) changes.push({was: e, now: n});
    }
    let of = then.size;
    for (const [k, n] of after) {
        if (then.has(k)) continue;
        of++;
        changes.push({was: null, now: n});
    }
    return {changes, of};
}

export function sameHandle(a: ReadHandle | null, b: ReadHandle | null): boolean {
    return a === b || (a !== null && b !== null && a.kind === b.kind && a.id === b.id);
}
