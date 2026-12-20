// A bot of several files run as the lab runs one: a script that runs another script, with a library file of its own,
// started, stepped and edited through its session.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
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

void worldTest(
    "a script that runs another and a library file of its own cuts willows, and is edited as it runs",
    async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", files: FILES, entry: ENTRY});
        const program = s.script?.program;
        assert.ok(program, "compiled");
        assert.deepEqual(program.files, [ENTRY, "scripts/woodcutter.ts", "lib/count.ts", "@fastrsc/library"]);
        const b = s.bot;
        const wood = () => b.log.filter((l) => l.server && l.text.includes("You get some wood")).length;
        const through = new Set<string>();
        for (let tick = 0; tick < 300 && wood() < 3; tick++) {
            await s.step();
            for (const c of b.run?.chain ?? []) if (c.f >= 0) through.add(program.files[program.fns[c.f].file]);
        }
        assert.ok(wood() >= 3, "cut 3 willow logs");
        assert.ok(through.has("scripts/woodcutter.ts"), "ran the woodcutter's functions");
        const runs = s.script?.state["lib/count.ts#runs"];
        assert.ok(typeof runs === "number" && runs > 0, "the library file's own state");
        assert.ok(
            Object.keys(s.script?.state ?? {}).some((k) => k.startsWith("scripts/woodcutter.ts#")),
            "the woodcutter's state, its own",
        );

        // An edit of the library file: its error is in it; fixed, the bot goes on, the file's variable kept.
        const broken = new Map([...FILES, ["lib/count.ts", "let runs = 0;\nexport function counted(): number {\n"]]);
        assert.match(s.input({k: "edit", files: broken, entry: ENTRY}) ?? "", /; lib\/count\.ts: Expected `\}`/);
        const kept = new Map([...FILES, ["lib/count.ts", `${COUNT}\nexport const edited = 1;\n`]]);
        assert.equal(s.input({k: "edit", files: kept, entry: ENTRY}), null);
        await s.step();
        const edited = s.script;
        assert.ok(edited);
        const after = edited.state["lib/count.ts#runs"];
        assert.ok(typeof after === "number" && typeof runs === "number" && after >= runs, "kept and counting");
        assert.equal(edited.program.sources[edited.program.files.indexOf("lib/count.ts")], kept.get("lib/count.ts"));
    },
);

void worldTest(
    "files that do not compile start the world all the same, the bot with no script until they do",
    async () => {
        const broken = new Map([...FILES, ["lib/count.ts", 'export function counted(): number { return "1"; }\n']]);
        const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", files: broken, entry: ENTRY});
        assert.equal(s.script, null);
        await s.step();
        await s.step();
        assert.ok(s.bot.client.view, "logged in");
        assert.equal(s.bot.stopped, null);
        assert.equal(s.bot.run, null, "ran nothing");
        assert.equal(s.input({k: "edit", files: FILES, entry: ENTRY}), null);
        await s.step();
        assert.ok(s.script, "the script, once it compiles");
    },
);
