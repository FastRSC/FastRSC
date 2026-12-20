// What the bot sees, read as calls.

export const scriptConfig: ScriptConfig = {};

export function onTick() {
    for (const npc of bot.npcs()) if (npc.def === NpcDef.MAN) return bot.attack(npc);
    const near = bot.players().filter((p) => p.x === bot.x).length;
    const tree = bot.scenery().find((s) => s.def === SceneryDef.TREE);
    const doors = bot.walls(); // every wall in sight
    const items = (bot.groundItems())
        .length;
    const first = bot.npcs()[0]?.index ?? -1;
    // bot.npcs in a comment is text, and bot.npcs() is called already.
    const called = bot.npcs().length + bot.walls().length;
    if (near + items + first + called > 0 && tree && doors) return idle();
    return idle();
}
