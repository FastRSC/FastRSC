// The memories as Maps: bot.memory's, and memory.world, memory.user and memory.of(name).

export const scriptConfig: ScriptConfig = {};

let runs = (bot.memory.get<number>("runs") ?? 0) + 1;

export function onTick() {
    bot.memory.set("runs", runs);
    const key = `seen${bot.x}`;
    if (!bot.memory.has(key)) bot.memory.set(key, [bot.x, bot.y]);
    bot.memory.set("a", 1).set("b", bot.memory.get("a"));
    if (bot.memory.size > 10 || bot.memory.has(key + "!")) bot.memory.clear();
    for (const k of bot.memory.keys()) bot.memory.delete(k);
    memory.world.set("leader", "me");
    memory.world.getAndIncrement("count");
    memory.world.getAndAdd(key, runs * 2);
    memory.world.setIfAbsent("first", "me");
    const all = [...memory.world.keys()].length + memory.world.size;
    const other = memory.of("bot2")!.get<number>("runs") ?? 0;
    const third = memory.of("bot3")?.get<number>("runs") ?? 0;
    if (memory.of("bot2")!.has("runs")) memory.world.delete("leader");
    memory.user.set("seen", all + other + third);
    if (memory.user.get("seen") === undefined) memory.user.getAndIncrement("u");
    return idle();
}
