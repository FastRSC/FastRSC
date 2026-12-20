// Records the lab's runtime (web/frontend/src/lab/bots/lang/machine.ts, bot-lang-rs in WebAssembly) running scenarios
// in the lab's world, the real game's compiled to WebAssembly (web/frontend/src/lab/bots/game), for bot-lang-rs's
// differential test: each program's IR, and per tick every Host call with its answer, the whole TickResult and the
// state when it was written. The runtime replays the answers and must give the same. tests/corpus.json.gz is what
// this recorded of the TypeScript interpreter the runtime replaced, kept as the fixture: a corpus recorded now is the
// runtime's own, of the lab's host as it answers now.
//
// With a second file, every walk rule the scenarios asked (machine.ts `walkCut`, `walkFollows`: what of a script's
// walk is sent, and whether its bot follows its route's stretch), each once, with the lab's answer:
// tests/walks.json.gz, which tests/walks.rs asks the runtime's own rule (src/walks.rs), as the ruler and a hosted
// world call it.
//
//   node bot-lang-rs/harness/record.ts [corpus.json.gz [walks.json.gz]]
//
// It reads the world's module and bundle where Gradle's :web:frontend:test puts them (game/nodeWorld.ts). The scenarios,
// together in one world, each bot at its template's place: the templates over thousands of ticks on several seeds,
// some evaluated every tick, the world disturbed at random through the lab's calls on it as the lab's page does
// (deaths, a mugger set on the bot, teleports, coins); the scripts of lang.test.ts as those tests run them; and
// scripts/*.ts here, which reach every value, fault and mark the runtime has. Beside them, text vectors: what
// JavaScript makes of numbers and strings the runtime shows.

import { createWriteStream } from "node:fs";
import { finished } from "node:stream/promises";
import { createGzip } from "node:zlib";
import {
  itemId,
  SKILLS,
} from "../../web/frontend/src/lab/bots/gamedata/index.ts";
import { clientView } from "../../web/frontend/src/lab/bots/game/facts.ts";
import type {
  LabBot,
  Script,
  Setup,
} from "../../web/frontend/src/lab/bots/game/lab.ts";
import { bootLabWorld } from "../../web/frontend/src/lab/bots/game/nodeWorld.ts";
import { startOf } from "../../web/frontend/src/lab/bots/game/start.ts";
import { Stage } from "../../web/frontend/src/lab/bots/game/stage.ts";
import { compileModules } from "../../web/frontend/src/lab/bots/lang/compiler.ts";
import { irJson } from "../../web/frontend/src/lab/bots/lang/export.ts";
import { hostOf } from "../../web/frontend/src/lab/bots/lang/host.ts";
import type { Compiled } from "../../web/frontend/src/lab/bots/lang/ir.ts";
import { words } from "../../web/frontend/src/lab/bots/lang/view.ts";
import {
  start,
  tapWalks,
  tick,
} from "../../web/frontend/src/lab/bots/lang/machine.ts";
import {
  isCmd,
  isDef,
  isTick,
  type Host,
  type Mark,
  type State,
  type TickResult,
  type Value,
} from "../../web/frontend/src/lab/bots/lang/value.ts";
import {
  CLICKER,
  edgeScripts,
  LANG,
  lang,
  modulesProgram,
  source,
  WILLOWS,
} from "./sources.ts";

/** A script's source alone, or a program's files, its entry first. */
type Src = string | Map<string, string>;

function compiled(src: Src, name: string): Compiled {
  const files = typeof src === "string" ? new Map([["script.ts", src]]) : src;
  const r = compileModules(files, [...files.keys()][0]);
  if (!r.ok) {
    const at = (e: (typeof r.errors)[number]) =>
      files.get(e.file)?.slice(e.at, e.end) ?? "";
    throw new Error(
      `${name}: ${r.errors.map((e) => `${e.file}: ${at(e)}: ${e.message}`).join("\n")}`,
    );
  }
  return r.program;
}

/**
 * A value as the corpus writes it: what JSON lacks (undefined, NaN, ±Infinity, -0, handles, defs, commands) as
 * objects.
 */
function enc(v: Value): unknown {
  if (v === undefined) return { u: 1 };
  if (typeof v === "number")
    return Number.isFinite(v) && !Object.is(v, -0)
      ? v
      : { n: Object.is(v, -0) ? "-0" : String(v) };
  if (v === null || typeof v === "boolean" || typeof v === "string") return v;
  if (Array.isArray(v)) return v.map(enc);
  if (isCmd(v)) return { c: v.fn, p: v.cmd };
  if (isDef(v)) return { d: v.def, id: v.id };
  if (isTick(v)) return { t: enc(v.tick) };
  return { h: v.handle, of: v.of };
}

const encArgs = (a: Value[] | null) => (a == null ? null : a.map(enc));

/** The host, each call noted with its answer, in order. */
function recorder(h: Host, calls: unknown[]): Host {
  return {
    // What its answers are read from is the watch's to know, no call of the script's; so is a test of facts said
    // whole.
    ...(h.watched && h.version
      ? { watched: h.watched, version: h.version }
      : {}),
    testing: () => h.testing?.(),
    tested: (t, holds) => h.tested?.(t, holds) ?? false,
    // What the host charges and faults as it answers, noted before the call it answers.
    meter: (m) =>
      h.meter?.({
        left: m.left,
        charge: (units) => {
          calls.push(["charge", units]);
          m.charge(units);
        },
        fault: (message) => {
          calls.push(["fault", message]);
          m.fault(message);
        },
      }),
    bot: (name, args) => {
      const r = h.bot(name, args);
      calls.push(["bot", name, encArgs(args), enc(r)]);
      return r;
    },
    member: (on, name, args) => {
      const r = h.member(on, name, args);
      calls.push(["member", enc(on), name, encArgs(args), enc(r)]);
      return r;
    },
    command: (fn, args) => {
      const r = h.command(fn, args);
      const a =
        "warn" in r
          ? { warn: r.warn }
          : "fault" in r
            ? { fault: r.fault }
            : { p: r.packet, why: r.why };
      calls.push(["command", fn, encArgs(args), a]);
      return r;
    },
    def: (d, name) => {
      const r = h.def(d, name);
      calls.push(["def", enc(d), name, enc(r)]);
      return r;
    },
    lookup: (kind, by, key) => {
      const r = h.lookup(kind, by, key);
      calls.push([
        "lookup",
        kind,
        by,
        enc(key),
        typeof r === "string" ? { err: r } : enc(r),
      ]);
      return r;
    },
    lacks: (v) => {
      const r = h.lacks(v);
      calls.push(["lacks", enc(v), r]);
      return r;
    },
    // Asked with the trace alone: a run without it goes past it (tests/replay).
    shown: (v) => {
      const r = h.shown?.(v) ?? null;
      calls.push(["shown", enc(v), r]);
      return r;
    },
    compare: (on, name, args, op, rhs) => {
      const r = h.compare(on, name, args, op, rhs);
      calls.push([
        "compare",
        on == null ? null : enc(on),
        name,
        encArgs(args),
        op,
        enc(rhs),
        r,
      ]);
      return r;
    },
  };
}

function encMark(m: Mark): unknown[] {
  const at = [m.k, m.at, m.end, m.file];
  switch (m.k) {
    case "if":
      return [...at, m.holds, m.parts];
    case "test":
      return [...at, m.holds];
    case "loop":
      return [...at, m.n];
    case "case":
      return [...at, m.value];
    case "ran":
      return at;
    case "step":
      return [...at, m.fn, m.state, m.why, m.source];
  }
}

function encResult(r: TickResult): unknown {
  return {
    sent: r.sent.map((x) => [
      x.packet,
      x.fn,
      x.why,
      x.site.at,
      x.site.end,
      x.site.file,
    ]),
    marks: r.marks.map(encMark),
    chain: r.chain.map((c) => [c.fn, c.f, c.at, c.end, c.file]),
    wrote: r.wrote,
    error: r.error && [r.error.message, r.error.at, r.error.end, r.error.file],
    work: r.work,
    host: r.host,
    by: { ...r.by },
  };
}

const encState = (s: State) =>
  Object.fromEntries(Object.entries(s).map(([k, v]) => [k, enc(v)]));

interface Recording {
  name: string;
  program: string;
  start: { calls: unknown[]; state: unknown; consts: unknown };
  ticks: { calls: unknown[]; result: unknown; state?: unknown }[];
  /** The world's ticks that ran nothing and sent the last run's commands again. */
  skipped?: number;
}

const programs: Record<string, string> = {};
const recordings: Recording[] = [];
// Every walk rule asked, each once, as its JSON.
const walksAsked = new Set<string>();
tapWalks((asked) => walksAsked.add(JSON.stringify(asked)));

const stage = await Stage.of(await bootLabWorld());
// Where the world's view tables part from its bots' clients, each tick (viewTables.ts `checkTables`).
stage.tableChecks = { views: 0, parted: new Map(), samples: process.env.TABLE_SAMPLES ? new Map() : undefined };
let bots = 0;

/** The template each program is, whose scriptConfig's start its bot starts at; the woodcutter's for the rest. */
const TEMPLATE: Record<string, string> = {
  clicker: "woodcutter.ts",
  miner: "miner.ts",
  powerchopper: "powerchopper.ts",
  oreminer: "oreminer.ts",
  fighter: "fighter.ts",
  shopper: "shopper.ts",
  lootrun: "lootrun.ts",
  fisher: "fisher.ts",
  fishcook: "fishcook.ts",
  stallthief: "stallthief.ts",
  harvest: "harvest.ts",
  shearer: "harvest.ts",
  processor: "processor.ts",
};

/** A bot of its own name, set up as `setup` says. */
function join(setup: Omit<Setup, "name">): Promise<LabBot> {
  bots++;
  return stage.join({ ...setup, name: `Rec${String(bots)}` });
}

function placed(programName: string): Omit<Setup, "name"> {
  const file = TEMPLATE[programName] ?? "woodcutter.ts";
  return startOf(compiled(source(file), file).config, "radium").setup;
}

/** A scenario's script, started for a bot set up as `setup` says, and its recording. */
class Rec {
  bot: LabBot;
  readonly b: Script;
  readonly out: Recording;
  readonly setup: Omit<Setup, "name">;

  private constructor(
    bot: LabBot,
    b: Script,
    out: Recording,
    setup: Omit<Setup, "name">,
  ) {
    this.bot = bot;
    this.b = b;
    this.out = out;
    this.setup = setup;
  }

  get home(): { x: number; y: number } {
    return { x: this.setup.x, y: this.setup.y };
  }

  static async make(
    name: string,
    programName: string,
    src: Src,
    setup: Omit<Setup, "name">,
  ): Promise<Rec> {
    const program = compiled(src, name);
    programs[programName] ??= irJson(program);
    if (programs[programName] !== irJson(program))
      throw new Error(`${programName} compiled two ways`);
    const bot = await join(setup);
    const calls: unknown[] = [];
    const st = start(
      program,
      recorder(
        hostOf(
          clientView(bot.client, bot.refs, bot.followed),
          bot.client.realm,
        ),
        calls,
      ),
    );
    const out = {
      name,
      program: programName,
      start: { calls, state: encState(st.state), consts: encState(st.consts) },
    };
    const rec = new Rec(bot, { program, ...st }, { ...out, ticks: [] }, setup);
    recordings.push(rec.out);
    return rec;
  }

  private note(calls: unknown[], r: TickResult) {
    this.out.ticks.push({
      calls,
      result: encResult(r),
      ...(r.wrote ? { state: encState(this.b.state) } : {}),
    });
  }

  /** One tick of the script, the world not moving. */
  once(): TickResult {
    const calls: unknown[] = [];
    const view = clientView(this.bot.client, this.bot.refs, this.bot.followed);
    const host = recorder(hostOf(view, this.bot.client.realm), calls);
    const r = tick(this.b.program, this.b.state, this.b.consts, host);
    this.note(calls, r);
    return r;
  }

  /** The script's part of a game tick, as the lab runs it: it runs when something it read or a variable changed. */
  step() {
    const calls: unknown[] = [];
    const before = this.bot.run;
    const send = (bytes: Uint8Array) =>
      stage.world.send(this.bot.client.conn, bytes);
    this.bot.step(this.b, send, (h) => recorder(h, calls));
    if (this.bot.run !== before && this.bot.run) this.note(calls, this.bot.run);
    else this.out.skipped = (this.out.skipped ?? 0) + 1;
  }

  /**
   * `n` game ticks; a stopped bot goes on, and one the world dropped (a character that does nothing for 5 minutes is
   * logged out) logs in again as it was set up, its script running on.
   */
  async run(n: number, each: () => void = () => undefined) {
    for (let i = 0; i < n; i++) {
      if (stage.world.world.closed(this.bot.client.conn)) {
        const always = this.bot.always;
        stage.leave(this.bot);
        this.bot = await join(this.setup);
        this.bot.always = always;
      }
      each();
      this.step();
      if (this.bot.stopped) this.resume();
      await stage.next();
    }
  }

  resume() {
    this.bot.stopped = null;
    this.bot.reads = null;
  }

  /** Killed, and back at its start once it has respawned. */
  async die() {
    await stage.kill(this.bot);
    await stage.teleport(this.bot, this.home.x, this.home.y);
  }
}

function mulberry(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Disturbs the world now and then, as the lab's page can: what a long run of a real bot meets. Each is made at the next
 * tick boundary, the bot running on meanwhile.
 */
function disturb(r: Rec, rnd: () => number) {
  if (rnd() > 1 / 200) return;
  const x = rnd();
  const b = r.bot;
  if (x < 0.25) {
    stage.orderKill(b);
    stage.orderTeleport(b, r.home.x, r.home.y);
  } else if (x < 0.55) stage.orderAttack(b);
  else if (x < 0.8) {
    const to = Stage.somewhereNear(b, 8, 20, rnd);
    if (to) stage.orderTeleport(b, to.x, to.y);
  } else stage.orderCoins(b, 1 + Math.floor(rnd() * 60));
}

/** A script over `ticks` game ticks of a disturbed world; a stopped bot goes on. */
async function long(
  name: string,
  programName: string,
  src: Src,
  seed: number,
  ticks: number,
  always = false,
) {
  const r = await Rec.make(name, programName, src, placed(programName));
  r.bot.always = always;
  const rnd = mulberry(seed * 7919 + ticks);
  await r.run(ticks, () => disturb(r, rnd));
}

const scenarios: (() => Promise<void>)[] = [];
const scenario = (f: () => Promise<void>) => scenarios.push(f);

// The templates, long and disturbed, change-driven as the lab runs them and every tick.
for (const seed of [1, 7, 31, 1234]) {
  scenario(() =>
    long(
      `woodcutter seed ${seed}`,
      "woodcutter",
      source("woodcutter.ts"),
      seed,
      2000,
    ),
  );
  scenario(() =>
    long(`miner seed ${seed}`, "miner", source("miner.ts"), seed, 2000),
  );
}
scenario(() =>
  long(
    "woodcutter every tick",
    "woodcutter",
    source("woodcutter.ts"),
    99,
    3500,
    true,
  ),
);
// A woodcutter that clicks its tree every tick, batching or not: the most a script asks of the runtime.
scenario(() => long("clicker every tick", "clicker", CLICKER, 97, 3500, true));
scenario(() => long("clicker seed 5", "clicker", CLICKER, 5, 2000));
scenario(() =>
  long("miner every tick", "miner", source("miner.ts"), 98, 3500, true),
);

// The lab's other scripts, the ports, long and disturbed: each reaches facts and commands the templates do not.
const PORTS = [
  "fighter",
  "oreminer",
  "powerchopper",
  "shopper",
  "lootrun",
  "fisher",
  "fishcook",
  "stallthief",
];
const harvest = (shear: boolean) => {
  const src = source("harvest.ts");
  const flag = /const shear = (true|false);/;
  if (!flag.test(src))
    throw new Error("harvest.ts has no `const shear = …;` to set");
  return src.replace(flag, `const shear = ${String(shear)};`);
};
for (const name of PORTS)
  scenario(() => long(`${name} seed 3`, name, source(`${name}.ts`), 3, 1500));
scenario(() => long("harvest seed 3", "harvest", harvest(false), 3, 1500));
scenario(() =>
  long("processor seed 3", "processor", source("processor.ts"), 3, 1500),
);
scenario(() =>
  long(
    "stallthief every tick",
    "stallthief",
    source("stallthief.ts"),
    8,
    1500,
    true,
  ),
);
scenario(() => long("shearer seed 4", "shearer", harvest(true), 4, 1500));
scenario(async () => {
  const r = await Rec.make(
    "processor with sapphires",
    "processor",
    source("processor.ts"),
    {
      ...placed("processor"),
      bank: [{ id: itemId("uncut sapphire"), amount: 40 }],
    },
  );
  for (let i = 0; i < 600 && !r.bot.stopped; i++) {
    r.step();
    await stage.next();
  }
});

// The world's own: deaths, a fight, and an axe bought with coins.
scenario(async () => {
  const r = await Rec.make(
    "world: recovers after deaths",
    "woodcutter",
    source("woodcutter.ts"),
    placed("woodcutter"),
  );
  await r.run(40);
  await r.die();
  await r.run(300);
  await r.die();
  await r.run(1500);
});
scenario(async () => {
  // Where a death leaves it: Lumbridge, by Bob's axes, with coins and no axe.
  const r = await Rec.make(
    "world: buys an axe",
    "woodcutter",
    source("woodcutter.ts"),
    {
      x: 120,
      y: 648,
      levels: { [SKILLS.indexOf("Woodcut")]: 30 },
      inventory: [{ id: itemId("Coins"), amount: 30 }],
    },
  );
  await r.run(800);
});
scenario(async () => {
  const r = await Rec.make(
    "world: change-driven",
    "woodcutter",
    source("woodcutter.ts"),
    placed("woodcutter"),
  );
  await r.run(400);
  await r.die();
  await r.run(500);
  await stage.attack(r.bot);
  await r.run(350);
  await r.die();
  await r.run(1250);
});

// lang.test.ts, as it runs: the bot set up for each scenario, the world moved by the lab's calls between ticks.
scenario(async () => {
  const r = await Rec.make(
    "lang: rungs",
    "lang rungs",
    LANG.rungs,
    lang.ready(WILLOWS),
  );
  r.once();
  await stage.teleport(r.bot, lang.EAST.x, lang.EAST.y);
  r.once();
});
for (const name of ["lists", "five", "forever", "hints", "chop"]) {
  scenario(async () => {
    const r = await Rec.make(
      `lang: ${name}`,
      `lang ${name}`,
      LANG[name],
      lang.ready(WILLOWS),
    );
    r.once();
  });
}
scenario(async () => {
  const r = await Rec.make(
    "lang: grid",
    "lang grid",
    LANG.grid,
    lang.ready(WILLOWS),
  );
  for (let i = 0; i < 6; i++) r.once();
});
scenario(async () => {
  const r = await Rec.make(
    "lang: shadow",
    "lang shadow",
    LANG.shadow,
    lang.ready(WILLOWS),
  );
  r.once();
  await stage.teleport(r.bot, WILLOWS.x - 1, WILLOWS.y);
  r.once();
});
scenario(async () => {
  // Nothing held, the bank seen without a rune axe: it opens the bank, then warns.
  const r = await Rec.make("lang: explain", "lang explain", LANG.explain, {
    ...lang.ready(WILLOWS),
    inventory: [],
  });
  await r.run(60);
});
scenario(async () => {
  const r = await Rec.make(
    "lang: equip",
    "woodcutter",
    source("woodcutter.ts"),
    placed("woodcutter"),
  );
  r.once();
});
scenario(async () => {
  const r = await Rec.make(
    "lang: banking",
    "woodcutter",
    source("woodcutter.ts"),
    lang.ready(WILLOWS, 24, true),
  );
  r.once();
  r.once();
  await r.run(400);
});
scenario(async () => {
  // No willows within reach: it warns, and stops after 5 minutes without logs.
  const r = await Rec.make(
    "lang: no way to the willows",
    "woodcutter",
    source("woodcutter.ts"),
    {
      ...lang.ready({ x: 120, y: 648 }),
    },
  );
  r.once();
  for (let i = 0; i < 1000 && !r.bot.stopped; i++) {
    r.step();
    await stage.next();
  }
});
// The same scripts, long and disturbed, every tick.
for (const name of ["rungs", "lists", "hints", "chop", "shadow", "explain"]) {
  scenario(() =>
    long(`lang ${name} long`, `lang ${name}`, LANG[name], 5, 800, true),
  );
}
scenario(() => long("lang grid long", "lang grid", LANG.grid, 5, 40, true));

// A program of several files: each file's state and sites.
for (const seed of [2, 3]) {
  scenario(() =>
    long(
      `modules seed ${seed}`,
      "modules",
      modulesProgram(),
      seed,
      900,
      seed === 2,
    ),
  );
}

// The edge scripts: every value, fault and mark.
for (const [name, src] of edgeScripts()) {
  for (const seed of [2, 3])
    scenario(() =>
      long(`edge ${name} seed ${seed}`, `edge ${name}`, src, seed, 700, true),
    );
}

const t0 = performance.now();
await stage.act(...scenarios);
const recordMs = performance.now() - t0;

// Text as JavaScript makes it, beyond what the scripts reach: numbers as String() writes them (by their bits), names
// in words, strings quoted, a "$" replaced, strings compared and searched, a first letter capitalised.
const vrnd = mulberry(42);
const pick = (chars: string[], max: number) =>
  Array.from(
    { length: Math.floor(vrnd() * max) },
    () => chars[Math.floor(vrnd() * chars.length)],
  ).join("");
const bits = new DataView(new ArrayBuffer(8));
const numbers: [string, string][] = [];
for (let i = 0; i < 5000; i++) {
  const r = vrnd();
  let x: number;
  if (r < 0.4) {
    bits.setUint32(0, Math.floor(vrnd() * 2 ** 32));
    bits.setUint32(4, Math.floor(vrnd() * 2 ** 32));
    x = bits.getFloat64(0);
  } else if (r < 0.7)
    x = Math.round(vrnd() * 1e6) / 10 ** Math.floor(vrnd() * 12);
  else if (r < 0.85) x = (vrnd() - 0.5) * 10 ** Math.floor(vrnd() * 60 - 30);
  else
    x =
      Math.floor(vrnd() * 2 ** 53) *
      (vrnd() < 0.5 ? 1 : -1) *
      2 ** Math.floor(vrnd() * 30);
  bits.setFloat64(0, x);
  numbers.push([bits.getBigUint64(0).toString(16), String(x)]);
}
const idChars = [..."aAbBhHpPzZxXY09_$"];
const names = Array.from({ length: 3000 }, () => pick(idChars, 14)).filter(
  (n) => n !== "",
);
const textChars = [
  ..."ab Z$&'`1\"\\\n\t\u0001\u001fé日😀\u2028ßǆ𐐨\u00a0\ufeff",
];
const texts = Array.from({ length: 3000 }, () => pick(textChars, 10));
const vectors = {
  numbers,
  words: names.map((n) => [n, words(n)]),
  quoted: texts.map((t) => [t, JSON.stringify(t)]),
  replaced: texts.map((t) => [t, "no $ carried".replace("$", t)]),
  compared: texts
    .slice(1)
    .map((t, i) => [
      texts[i],
      t,
      texts[i] < t,
      texts[i].indexOf(t.slice(0, 2)),
      texts[i].length,
    ]),
  capped: texts.map((t) => [
    t,
    t.charAt(0).toUpperCase() + t.slice(1),
    t.trim(),
  ]),
};

const out =
  process.argv[2] ??
  new URL("../tests/corpus.json.gz", import.meta.url).pathname;
// Written a recording at a time: the whole corpus is more text than one string holds.
const gz = createGzip({ level: 9 });
const written = finished(gz.pipe(createWriteStream(out)));
let bytes = 0;
const put = (text: string) => {
  bytes += text.length;
  gz.write(text);
};
put(`{"programs":${JSON.stringify(programs)},"recordings":[`);
recordings.forEach((r, i) => put((i > 0 ? "," : "") + JSON.stringify(r)));
put(`],"vectors":${JSON.stringify(vectors)}}`);
gz.end();
await written;
const ticks = recordings.reduce((n, r) => n + r.ticks.length, 0);
const calls = recordings.reduce(
  (n, r) => n + r.ticks.reduce((m, t) => m + t.calls.length, 0),
  0,
);
console.log(
  `${recordings.length} scenarios, ${ticks} ticks, ${calls} host calls; ${bytes} bytes, gzipped to ${out}`,
);
if (process.argv[3]) {
  const walks = createGzip({ level: 9 });
  const done = finished(walks.pipe(createWriteStream(process.argv[3])));
  walks.end(`[${[...walksAsked].join(",\n")}]`);
  await done;
  console.log(
    `${String(walksAsked.size)} walk rules asked, to ${process.argv[3]}`,
  );
}
console.log(
  `the view tables against ${String(stage.tableChecks.views)} views a tick of the bots' clients: ${
    stage.tableChecks.parted.size === 0
      ? "they agree"
      : [...stage.tableChecks.parted].map(([k, n]) => `${k} ${String(n)}`).join("; ")
  }`,
);
if (stage.tableChecks.samples)
  for (const [k, l] of stage.tableChecks.samples) console.log(`${k}:\n  ${l.join("\n  ")}`);
const peak = Math.round(process.resourceUsage().maxRSS / 1024);
console.log(
  `recorded in ${(recordMs / 1000).toFixed(0)} s, ${String(stage.world.ticks)} world ticks; ${peak} MiB at most`,
);
// The world's timers would keep Node running.
process.exit(0);
