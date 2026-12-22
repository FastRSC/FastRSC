// What Kimchi has that Radium has not, added to the bot API (bot.d.ts):
// its skills, and its own items, NPCs, scenery and quests. A script that can
// run on Radium names these only where it has checked `bot.realm`, or
// declares itself Kimchi's with `scriptConfig.realms`; the compiler holds it
// to that.

/// <reference path="./defs/kimchi/items.d.ts" />
/// <reference path="./defs/kimchi/npcs.d.ts" />
/// <reference path="./defs/kimchi/quests.d.ts" />
/// <reference path="./defs/kimchi/scenery.d.ts" />

/** Kimchi only: on Radium, asking for its level stops the bot. */
type KimchiSkill = keyof KimchiSkills & string;

/** The skills only Kimchi has, after the others in its stats menu. */
interface KimchiSkills {
    readonly Runecraft: true;
    readonly Harvesting: true;
}

interface Skills extends KimchiSkills {}
