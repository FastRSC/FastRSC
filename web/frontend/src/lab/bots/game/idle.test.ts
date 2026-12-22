// The library's moveOn in a fight, after the world's warning to stand still no longer: by the world's rules, it steps out
// of the fight where the fight's ticks count towards the logout, and fights on where they do not.
import assert from "node:assert/strict";
import {REALMS, type Realm} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";

/** Hit for little, and hitting back for less: a long fight. */
const CONFIG = `export const scriptConfig: ScriptConfig = {
    lab: {start: {x: 505, y: 441}, stats: {Attack: 1, Strength: 1, Defense: 30, Hits: 25}},
};
let fighting = false;
`;

/** Stands where it is, fighting back, and leaves a fight only as moveOn says. */
const STANDER = `import {moveOn} from "@fastrsc/library";
${CONFIG}
export function onTick(): Action {
    fighting = bot.inCombat;
    return (bot.inCombat ? moveOn() : done()) ?? idle();
}
`;

/** {@link STANDER}, which once told to move talks to a Monk of Zamorak beside it, which sets the monk on it. */
const MONK_TALKER = `import {moveOn, toldToMove} from "@fastrsc/library";
${CONFIG}
export function onTick(): Action {
    fighting = bot.inCombat;
    if (bot.inCombat) return moveOn() ?? idle();
    const monk = bot.nearestNpc(NpcId.MONK_OF_ZAMORAK);
    return toldToMove() && monk && monk.distance <= 1 ? bot.talkTo(monk) : idle();
}
`;

const NAME = "Idlefight";
const WARNING = "Please move to a new area";
/** The lead moveOn keeps on the logout, in ms. */
const LEAD_MS = 15000;
/** A mugger: an aggressive NPC (NpcDefs.json, id 21) that fights a low-levelled character on sight. */
const MUGGER = 21;
const MONK_OF_ZAMORAK = 140;
/** How long the NPC set on the bot stays, in minutes, fought or not. */
const SPAWN_MINUTES = 5;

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
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "5",
        ...oneFile(src),
        bots: [{name: NAME, entry: "script.ts"}],
    });
    try {
        const b = s.bot(NAME);
        assert.ok(b);
        const {tickMs, idleTimeOut} = s.world.traits;
        const online = () => b.report?.life === "running" && b.report.inWorld;
        let warned = NaN;
        for (let i = 0; i < 3000 && Number.isNaN(warned); i++) {
            await s.step();
            warned = b.log.find((l) => l.server && l.text.includes(WARNING))?.tick ?? NaN;
        }
        assert.ok(!Number.isNaN(warned), "warned");
        const lead = warned + idleTimeOut - LEAD_MS / tickMs;
        while (s.tick < lead - 20) await s.step();
        const at = b.report?.at;
        assert.ok(at, "in the world");
        // At the tick boundary, as the lab's attack poke spawns one.
        const made = await s.world.spawnNpc(npc, at[0], at[1] + 1, radius, SPAWN_MINUTES);
        assert.equal(made.refused, null, "spawned");
        let fought = -1;
        let stepped = -1;
        while (s.tick < warned + idleTimeOut + 20 && online()) {
            const inFight = b.state["script.ts#fighting"] === "true";
            if (inFight && fought < 0) fought = s.tick;
            if (fought >= 0 && !inFight) break;
            const before = b.run;
            await s.step();
            if (inFight && stepped < 0 && b.run !== before && b.run?.sent.some((x) => x.packet.k === "walk"))
                stepped = s.tick;
        }
        const tail = b.log
            .slice(-8)
            .map((l) => `${String(l.tick)} ${l.text}`)
            .join("\n");
        return {warned, lead, fought, stepped, until: s.tick, online: online(), tail};
    } finally {
        s.close();
    }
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
