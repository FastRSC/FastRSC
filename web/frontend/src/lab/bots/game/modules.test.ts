// A bot of several files run as the lab runs one: a script that runs another script, with a library file of its own,
// started, stepped and edited through its session.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {irJson} from "../lang/export.ts";
import {compileModules, type Files} from "../lang/modules.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

const ENTRY = "scripts/chopper.ts";
const COUNT = `let runs = 0;

export function counted(): number {
    runs += 1;
    return runs;
}
`;
const FILES = new Map([
    [
        ENTRY,
        `import {onTick as chop, scriptConfig as woodcutter} from "./woodcutter";
import {counted} from "../lib/count";

export const scriptConfig = woodcutter;

export function onTick(): Action {
    return counted() > 0 ? chop() : idle();
}
`,
    ],
    ["scripts/woodcutter.ts", readFileSync(new URL("../scripts/woodcutter.ts", import.meta.url), "utf8")],
    ["lib/count.ts", COUNT],
]);

const BOT = "Chopper";
const BOTS = [{name: BOT, entry: ENTRY}];

/** The IR the engine runs for `files`' entry. */
function irOf(files: Files): string {
    const r = compileModules(files, ENTRY);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return irJson(r.program);
}

void worldTest(
    "a script that runs another and a library file of its own cuts willows, and is edited as it runs",
    async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", files: FILES, bots: BOTS});
        const r = compileModules(FILES, ENTRY);
        assert.ok(r.ok, "compiled");
        const program = r.program;
        assert.deepEqual(program.files, [ENTRY, "scripts/woodcutter.ts", "lib/count.ts", "@fastrsc/library"]);
        const b = s.bot(BOT);
        assert.ok(b);
        assert.equal(b.ir, irJson(program), "the engine runs the files' program");
        const wood = () => b.log.filter((l) => l.server && l.text.includes("You get some wood")).length;
        const through = new Set<string>();
        for (let tick = 0; tick < 300 && wood() < 3; tick++) {
            await s.step();
            for (const c of b.run?.chain ?? []) if (c.f >= 0) through.add(program.files[program.fns[c.f].file]);
        }
        assert.ok(wood() >= 3, "cut 3 willow logs");
        assert.ok(through.has("scripts/woodcutter.ts"), "ran the woodcutter's functions");
        const runs = Number(b.state["lib/count.ts#runs"]);
        assert.ok(runs > 0, "the library file's own state");
        assert.ok(
            Object.keys(b.state).some((k) => k.startsWith("scripts/woodcutter.ts#")),
            "the woodcutter's state, its own",
        );

        // An edit of the library file: its error is in it; fixed, the bot goes on, the file's variable kept.
        const broken = new Map([...FILES, ["lib/count.ts", "let runs = 0;\nexport function counted(): number {\n"]]);
        assert.match(s.input({k: "edit", files: broken}) ?? "", /lib\/count\.ts: Expected `\}`/);
        const kept = new Map([...FILES, ["lib/count.ts", `${COUNT}\nexport const edited = 1;\n`]]);
        assert.equal(s.input({k: "edit", files: kept}), null);
        await s.step();
        const after = Number(b.state["lib/count.ts#runs"]);
        assert.ok(after >= runs, "kept and counting");
        assert.equal(b.ir, irOf(kept), "the engine runs the edited program");
        s.close();
    },
);

void worldTest(
    "files that do not compile start the world all the same, the bot standing with no script of them until they do",
    async () => {
        const broken = new Map([...FILES, ["lib/count.ts", 'export function counted(): number { return "1"; }\n']]);
        const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", files: broken, bots: BOTS});
        const b = s.bot(BOT);
        assert.ok(b);
        assert.equal(b.scripted, false, "no script of its files");
        await s.step();
        await s.step();
        assert.ok(b.report?.inWorld, "logged in");
        assert.equal(b.stopped, null);
        assert.ok(
            !Object.keys(b.state).some((k) => k.startsWith("lib/") || k.startsWith("scripts/")),
            "ran nothing of its files",
        );
        assert.equal(s.input({k: "edit", files: FILES}), null);
        await s.step();
        assert.equal(b.ir, irOf(FILES), "the script, once it compiles");
        s.close();
    },
);
