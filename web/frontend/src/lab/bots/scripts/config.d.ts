// A script's settings, read when it is compiled: nothing here runs, and it
// costs nothing.

/**
 * A script's settings, as it exports them:
 * `export const scriptConfig: ScriptConfig = {lab: {…}}`. Written out, not
 * worked out (numbers, texts, defs, lists and objects), and never read by its
 * ticks.
 */
interface ScriptConfig {
    /**
     * The realms the script runs on: every realm where it names none. Its
     * onTick runs on these alone, so what only they have is used without
     * checking `bot.realm`; elsewhere, what a realm it runs on has not is an
     * error. The lab does not run it on another.
     */
    readonly realms?: readonly Realm[];
    /**
     * Where the lab, and `fastrsc run`, start the bot, and what it has there.
     */
    readonly lab?: LabStart;
}

/**
 * A bot's start in the lab: its tile, its levels, what it holds and has banked,
 * its quests and its cache; and on each realm what differs there, each field
 * given in place of the shared one.
 */
interface LabStart extends LabFields {
    readonly start: {readonly x: number; readonly y: number};
    readonly radium?: LabFields;
    readonly kimchi?: LabFields;
}

interface LabFields {
    readonly start?: {readonly x: number; readonly y: number};
    /**
     * Levels by skill, current and maximum alike; the rest at the game's start.
     */
    readonly stats?: {readonly [S in Skill]?: number};
    /**
     * The pack, in order: a stack of what stacks, else `amount` slots of one
     * each; in hand where `worn`.
     */
    readonly inventory?: readonly {
        readonly item: ItemDef;
        readonly amount: number;
        readonly worn?: boolean;
    }[];
    /** The bank, in order: a stack each. */
    readonly bank?: readonly {
        readonly item: ItemDef;
        readonly amount: number;
    }[];
    /**
     * Quest stages by quest name, as the quest list names them (hover a name
     * for what its stages mean): `{"Cook's assistant": 1}`. `"done"` is every
     * quest of the realm done; `{all: "done", …}` is every quest done but the
     * ones it names, at their stages. The quest points are the done quests'.
     */
    readonly quests?: "done" | QuestStages;
    /**
     * The character's cache, by key: a whole number, a text or true or false.
     */
    readonly cache?: {readonly [key: string]: number | string | boolean};
}

/** Quest stages by quest name; `all: "done"` is every other quest done. */
type QuestStages = {readonly all?: "done"} & {
    readonly [Q in keyof QuestNames]?: QuestStage;
};

/**
 * A quest's stage: `0` not started, `-1` done, and each quest's own between
 * (hover the quest's name). A few quests end at `-2` instead, done another way.
 */
type QuestStage = number;
