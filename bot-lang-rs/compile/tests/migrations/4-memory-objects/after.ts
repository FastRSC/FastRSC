// The memories as Maps: bot.memory's, and memory.world, memory.user and memory.of(name).

export const scriptConfig: ScriptConfig = {};

let runs = (bot.memory["runs"] ?? 0) + 1;

export function onTick() {
    bot.memory["runs"] = runs;
    const key = `seen${bot.x}`;
    if (!(key in bot.memory)) bot.memory[key] = [bot.x, bot.y];
    bot.memory["a"] = 1;
    bot.memory["b"] = bot.memory["a"];
    if (Object.keys(bot.memory).length > 10 || ((key + "!") in bot.memory)) for (const key of Object.keys(bot.memory)) delete bot.memory[key];
    for (const k of Object.keys(bot.memory)) delete bot.memory[k];
    bot.worldMemory["leader"] = "me";
    bot.worldMemory["count"] = (bot.worldMemory["count"] ?? 0) + 1;
    bot.worldMemory[key] = (bot.worldMemory[key] ?? 0) + (runs * 2);
    if (!("first" in bot.worldMemory)) bot.worldMemory["first"] = "me";
    const all = [...Object.keys(bot.worldMemory)].length + Object.keys(bot.worldMemory).length;
    const other = bot.botMemory("bot2")!["runs"] ?? 0;
    const third = bot.botMemory("bot3")?.["runs"] ?? 0;
    if (("runs" in bot.botMemory("bot2")!)) delete bot.worldMemory["leader"];
    bot.userMemory.set("seen", all + other + third);
    if (bot.userMemory.get("seen") === undefined) bot.userMemory.getAndIncrement("u");
    return idle();
}
