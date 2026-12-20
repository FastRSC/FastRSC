// The runtime's cost as the lab runs it, in WebAssembly with its host in TypeScript (lang/machine.ts), on the corpus's
// long runs, the host answering from answers decoded beforehand, as bot-lang-rs's benches/tick.rs runs it natively:
// the difference is what crossing to the host costs.
//
//   node bot-lang-rs/harness/bench.ts [scenario substring...]

import {readFileSync} from "node:fs";
import {gunzipSync} from "node:zlib";
import {irOfJson} from "../../web/frontend/src/lab/bots/lang/export.ts";
import {start, tick} from "../../web/frontend/src/lab/bots/lang/machine.ts";
import {defValue, type Def, type Host, type Value} from "../../web/frontend/src/lab/bots/lang/value.ts";

type Call = unknown[];
interface Recording {
    name: string;
    program: string;
    start: {calls: Call[]};
    ticks: {calls: Call[]}[];
}

const corpus = JSON.parse(
    gunzipSync(readFileSync(new URL("../tests/corpus.json.gz", import.meta.url))).toString("utf8"),
) as {programs: Record<string, string>; recordings: Recording[]};

const SCENARIOS = [
    "woodcutter every tick",
    "miner every tick",
    "clicker every tick",
    "woodcutter seed 1",
    "edge facts seed 2",
];
const filter = process.argv.slice(2);

/** A recorded value, decoded once: made fresh at each answer, as a host makes it. */
function dec(j: unknown): Value {
    if (j === null || typeof j !== "object") return j as Value;
    if (Array.isArray(j)) return j.map(dec);
    const o = j as Record<string, unknown>;
    if ("u" in o) return undefined;
    if ("n" in o) return Number(o.n);
    if ("d" in o) return defValue(o.d as Def["def"], o.id as number);
    return {handle: o.h as string, of: o.of};
}

function fresh(v: Value): Value {
    if (Array.isArray(v)) return v.map(fresh);
    if (v !== null && typeof v === "object" && "handle" in v) return {handle: v.handle, of: v.of};
    return v;
}

function answers(calls: Call[]): unknown[] {
    // The names the trace's words asked are no answers of a run's without it.
    return calls.filter((c) => c[0] !== "shown").map((c) => {
        const a = c.at(-1);
        if (c[0] === "command") return a;
        if (c[0] === "compare" || c[0] === "lacks") return a;
        if (c[0] === "lookup")
            return typeof a === "object" && a !== null && "err" in a ? (a as {err: string}).err : dec(a);
        return dec(a);
    });
}

class Quick implements Host {
    pos = 0;
    as: unknown[];
    constructor(as: unknown[]) {
        this.as = as;
    }
    bot(): Value {
        return fresh(this.as[this.pos++] as Value);
    }
    member(): Value {
        return fresh(this.as[this.pos++] as Value);
    }
    command() {
        const a = this.as[this.pos++] as {warn: string} | {fault: string} | {p: never; why: string};
        return "warn" in a || "fault" in a ? a : {packet: a.p, why: a.why};
    }
    def(): Value {
        return fresh(this.as[this.pos++] as Value);
    }
    lookup() {
        return this.as[this.pos++] as Def | string;
    }
    lacks() {
        return this.as[this.pos++] as string | null;
    }
    compare() {
        return this.as[this.pos++] as boolean | null;
    }
}

for (const rec of corpus.recordings) {
    if (filter.length > 0 ? !filter.some((f) => rec.name.includes(f)) : !SCENARIOS.includes(rec.name)) continue;
    const program = irOfJson(corpus.programs[rec.program], []);
    const startAnswers = answers(rec.start.calls);
    const all: unknown[] = [];
    const at: number[] = [];
    for (const t of rec.ticks) {
        at.push(all.length);
        all.push(...answers(t.calls));
    }
    const pass = () => {
        const host = new Quick(startAnswers);
        const {state, consts} = start(program, host);
        host.as = all;
        let work = 0;
        for (let i = 0; i < rec.ticks.length; i++) {
            host.pos = at[i];
            work += tick(program, state, consts, host).work;
        }
        return work;
    };
    for (let i = 0; i < 5; i++) pass();
    const reps = Math.max(1, Math.floor(300_000 / rec.ticks.length));
    const runs: number[] = [];
    for (let r = 0; r < 9; r++) {
        const t = process.hrtime.bigint();
        for (let i = 0; i < reps; i++) pass();
        runs.push(Number(process.hrtime.bigint() - t) / (reps * rec.ticks.length));
    }
    runs.sort((a, b) => a - b);
    console.log(
        `${rec.name.padEnd(24)} ${String(rec.ticks.length).padStart(6)} ticks: ns/tick min ${runs[0].toFixed(0)} med ${runs[4].toFixed(0)} max ${runs[8].toFixed(0)}`,
    );
}
