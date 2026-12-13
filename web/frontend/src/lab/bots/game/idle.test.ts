// The library's moveOn in a fight, after the world's warning to stand still no longer: by the world's rules, it steps out
// of the fight where the fight's ticks count towards the logout, and fights on where they do not.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {SKILLS} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {compile} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/run.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Script} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {MUGGER, Stage} from "./stage.ts";

const LIB = (() => {
    const r = compile(readFileSync(new URL("../scripts/library.ts", import.meta.url), "utf8"), null);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
})();

/** Stands where it is, fighting back, and leaves a fight only as moveOn says. */
const STANDER = `import {moveOn} from "@fastrsc/library";
export function onTick(): Action {
    return (bot.inCombat ? moveOn() : done()) ?? idle();
}
`;

/** {@link STANDER}, which once told to move talks to a Monk of Zamorak beside it, which sets the monk on it. */
const MONK_TALKER = `import {moveOn, toldToMove} from "@fastrsc/library";
export function onTick(): Action {
    if (bot.inCombat) return moveOn() ?? idle();
    const monk = bot.nearestNpc(NpcId.MONK_OF_ZAMORAK);
    return toldToMove() && monk && monk.distance <= 1 ? bot.talkTo(monk) : idle();
}
`;

const WARNING = "Please move to a new area";
/** The lead moveOn keeps on the logout, in ms. */
const LEAD_MS = 15000;
const MONK_OF_ZAMORAK = 140;
const skill = (name: (typeof SKILLS)[number]) => SKILLS.indexOf(name);

function scriptOf(src: string, b: LabBot): Script {
    const r = compile(src, LIB);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    const program: Compiled = r.program;
    return {
        program,
        library: LIB,
        ...start(program, LIB, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm)),
    };
}

interface Fight {
    warned: number;
    /** The tick moveOn would step out of a fight that counts towards the logout from: 15 s before it. */
    lead: number;
    /** The tick the fight began, and the tick the bot first walked in it; -1 for none. */
    fought: number;
    stepped: number;
    /** The tick its following ended. */
    until: number;
    /** Still logged in then. */
    online: boolean;
    /** The bot's last lines logged. */
    tail: string;
}

/**
 * A bot of `realm` running `src`, warned to move, and `npc` spawned within `radius` of the tile north of it 20 ticks
 * before the lead; followed till its fight ends, it is logged out, or 20 ticks past the logout.
 */
async function warnedFight(realm: Realm, src: string, npc: number, radius: number): Promise<Fight> {
    const stage = await Stage.of(await bootLabWorld(realm));
    let fight: Fight | null = null;
    await stage.act(async () => {
        // Hit for little, and hitting back for less: a long fight.
        const b = await stage.join({
            name: "Idlefight",
            x: 505,
            y: 441,
            levels: {[skill("Attack")]: 1, [skill("Strength")]: 1, [skill("Defense")]: 30, [skill("Hits")]: 25},
        });
        const s = scriptOf(src, b);
        const {tickMs, idleTimeOut} = b.client.traits;
        const view = () => clientView(b.client, b.refs, b.followed);
        const step = async () => {
            b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
            await stage.next();
        };
        let warned = NaN;
        for (let i = 0; i < 3000 && Number.isNaN(warned); i++) {
            await step();
            warned = view().me("heardAt", [WARNING]) as number;
        }
        assert.ok(!Number.isNaN(warned), "warned");
        const lead = warned + idleTimeOut - LEAD_MS / tickMs;
        while (b.client.tick < lead - 20) await step();
        stage.orderAttack(b, npc, radius);
        let fought = -1;
        let stepped = -1;
        while (b.client.tick < warned + idleTimeOut + 20 && stage.online(b)) {
            const inFight = view().me("inCombat", null) === true;
            if (inFight && fought < 0) fought = b.client.tick;
            if (fought >= 0 && !inFight) break;
            await step();
            if (inFight && stepped < 0 && b.run?.sent.some((x) => x.packet.k === "walk")) stepped = b.client.tick;
        }
        const tail = b.log
            .slice(-8)
            .map((l) => `${String(l.tick)} ${l.text}`)
            .join("\n");
        fight = {warned, lead, fought, stepped, until: b.client.tick, online: stage.online(b), tail};
        if (stage.online(b)) stage.leave(b);
    });
    assert.ok(fight);
    return fight;
}

const told = (f: Fight) =>
    `warned at ${String(f.warned)}; fight from ${String(f.fought - f.warned)}; stepped out at ` +
    `${f.stepped < 0 ? "never" : String(f.stepped - f.warned)}; followed till ${String(f.until - f.warned)}`;

for (const realm of REALMS) {
    void worldTest(`a fight running into the logout for standing still, on ${realm}`, async (t) => {
        const f = await warnedFight(realm, STANDER, MUGGER, 1);
        t.diagnostic(told(f));
        assert.ok(f.fought >= 0 && f.fought < f.lead, `in a fight before the lead; last logged:\n${f.tail}`);
        if (realm === "kimchi") {
            assert.ok(f.stepped >= f.lead, "stepped out at the lead");
            assert.ok(f.online, "not logged out");
        } else {
            assert.equal(f.stepped, -1, "fought on");
            assert.ok(f.until > f.lead, "past the lead");
            assert.ok(f.online, "not logged out");
        }
    });
}

void worldTest(
    "on Kimchi a fight with a Monk of Zamorak is fought on into the logout, not stepped out of",
    async (t) => {
        // Kimchi counts the fight's ticks, so moveOn would step out of a mugger's at the lead.
        const f = await warnedFight("kimchi", MONK_TALKER, MONK_OF_ZAMORAK, 0);
        t.diagnostic(told(f));
        assert.ok(f.fought >= 0 && f.fought < f.lead, `in a fight before the lead; last logged:\n${f.tail}`);
        assert.equal(f.stepped, -1, "fought on");
        assert.ok(f.until > f.lead, "past the lead");
    },
);
