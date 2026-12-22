// Where the lab starts a bot, and what it has there: its script's `scriptConfig.lab`, the tile, levels, pack, bank and
// quest stages set up through the world's test capability before its login, as a save would have left them, the quest
// points they give with them; the cache made as edits after it, a done quest's keys (gamedata/questsDone.ts) before the
// script's own. A script without one starts as a new character does, in Lumbridge with nothing.

import type {StaffEdit} from "../../../staff/api.ts";
import {has, item, KIMCHI_SKILLS, QUESTS, SKILLS} from "../gamedata/index.ts";
import {QUEST_DONE_CACHE} from "../gamedata/questsDone.ts";
import type {DefKind, Realm} from "../lang/api.ts";
import type {ConfigValue, DefRef} from "../lang/ir.ts";
import type {Setup} from "./lab.ts";

/** A bot's start: its setup but for the name, and the cache made after its login. */
export interface Start {
    setup: Omit<Setup, "name">;
    cache: StaffEdit[];
}

/** A start the script's scriptConfig asks for that the realm cannot give: the run does not start, saying why. */
export class StartRefused extends Error {}

type Fields = Partial<Record<string, ConfigValue>>;

/** What `scriptConfig.lab.quests` is, or its `all`, for every quest done. */
const DONE = "done";

/** Where a new character, and one that died, is: Lumbridge. */
const LUMBRIDGE = {x: 120, y: 648};

const isDef = (v: ConfigValue): v is DefRef =>
    typeof v === "object" && !Array.isArray(v) && typeof v.def === "string" && typeof v.id === "number";

/** `realm`'s start of a script whose scriptConfig is `config`; a fault of it in the realm throws, saying what. */
export function startOf(config: ConfigValue | undefined, realm: Realm): Start {
    const fields = (v: ConfigValue | undefined, at: string): Fields => {
        if (v === undefined) return {};
        if (typeof v !== "object" || Array.isArray(v) || isDef(v)) throw new StartRefused(`${at} is an object.`);
        return v;
    };
    const given = fields(config, "scriptConfig").lab;
    if (given === undefined) return {setup: {...LUMBRIDGE}, cache: []};
    // The realm's own fields in place of the shared ones.
    const {radium, kimchi, ...shared} = fields(given, "scriptConfig.lab");
    const lab: Fields = {...shared, ...fields(realm === "kimchi" ? kimchi : radium, `scriptConfig.lab.${realm}`)};
    if (lab.start === undefined) throw new StartRefused("scriptConfig.lab has no start: {start: {x, y}}.");
    const start = fields(lab.start, "scriptConfig.lab.start");
    const whole = (v: ConfigValue | undefined, at: string): number => {
        if (typeof v !== "number") throw new StartRefused(`${at} is a number.`);
        return v;
    };
    const def = (v: ConfigValue | undefined, kind: DefKind, at: string): number => {
        if (v === undefined || !isDef(v) || v.def !== kind) throw new StartRefused(`${at} is one of the ${kind} defs.`);
        if (!has(realm, kind, v.id))
            throw new StartRefused(`${at}: ${item(v.id).name} is Kimchi's, and this is Radium.`);
        return v.id;
    };
    const list = (v: ConfigValue | undefined, at: string): Fields[] => {
        if (v === undefined) return [];
        if (!Array.isArray(v)) throw new StartRefused(`${at} is a list.`);
        return v.map((x, i) => fields(x, `${at}[${String(i)}]`));
    };
    const skills: readonly string[] = realm === "kimchi" ? [...SKILLS, ...KIMCHI_SKILLS] : SKILLS;
    const levels: Record<number, number> = {};
    for (const [name, level] of Object.entries(fields(lab.stats, "scriptConfig.lab.stats"))) {
        const at = skills.indexOf(name);
        if (at < 0) throw new StartRefused(`scriptConfig.lab.stats: ${realm} has no skill ${name}.`);
        levels[at] = whole(level, `scriptConfig.lab.stats.${name}`);
    }
    const inventory = list(lab.inventory, "scriptConfig.lab.inventory").flatMap((s, i) => {
        const at = `scriptConfig.lab.inventory[${String(i)}]`;
        const id = def(s.item, "item", `${at}.item`);
        const amount = whole(s.amount, `${at}.amount`);
        const w = s.worn === true;
        return item(id).stackable ? [{id, amount, w}] : Array.from({length: amount}, () => ({id, amount: 1, w}));
    });
    const bank = list(lab.bank, "scriptConfig.lab.bank").map((s, i) => {
        const at = `scriptConfig.lab.bank[${String(i)}]`;
        return {id: def(s.item, "item", `${at}.item`), amount: whole(s.amount, `${at}.amount`)};
    });
    // "done", and `all: "done"`, are each of the realm's quests at -1, before the stages named.
    const stages = new Map<number, number>();
    if (typeof lab.quests === "string" && lab.quests !== DONE)
        throw new StartRefused(`scriptConfig.lab.quests is "${DONE}" or an object.`);
    const {all, ...named} = lab.quests === DONE ? {all: DONE} : fields(lab.quests, "scriptConfig.lab.quests");
    if (all !== undefined && all !== DONE) throw new StartRefused(`scriptConfig.lab.quests.all is "${DONE}".`);
    if (all === DONE) for (const q of QUESTS) if (realm === "kimchi" || !q.kimchiOnly) stages.set(q.id, -1);
    for (const [name, stage] of Object.entries(named)) {
        const q = QUESTS.find((k) => k.name === name);
        if (!q) throw new StartRefused(`scriptConfig.lab.quests: there is no quest ${name}.`);
        if (q.kimchiOnly && realm !== "kimchi")
            throw new StartRefused(`scriptConfig.lab.quests: ${name} is Kimchi's, and this is Radium.`);
        stages.set(q.id, whole(stage, `scriptConfig.lab.quests["${name}"]`));
    }
    // A done quest's keys as its completion leaves them, the script's own in place of any of the same key.
    const keys: Fields = {};
    for (const q of QUESTS) {
        const stage = stages.get(q.id);
        if (stage !== undefined) Object.assign(keys, QUEST_DONE_CACHE[q.name]?.[stage]);
    }
    Object.assign(keys, fields(lab.cache, "scriptConfig.lab.cache"));
    const cache = Object.entries(keys).map(([key, v]): StaffEdit => {
        if (typeof v === "boolean") return {kind: "cache", key, type: "boolean", value: String(v)};
        if (typeof v === "string") return {kind: "cache", key, type: "string", value: v};
        const n = whole(v, `scriptConfig.lab.cache["${key}"]`);
        return {kind: "cache", key, type: Math.abs(n) < 2 ** 31 ? "int" : "long", value: String(n)};
    });
    const setup: Omit<Setup, "name"> = {
        x: whole(start.x, "scriptConfig.lab.start.x"),
        y: whole(start.y, "scriptConfig.lab.start.y"),
    };
    if (Object.keys(levels).length > 0) setup.levels = levels;
    if (inventory.length > 0) setup.inventory = inventory;
    if (bank.length > 0) setup.bank = bank;
    if (stages.size > 0) setup.quests = Object.fromEntries(stages);
    return {setup, cache};
}
