// Follows another of the user's bots by what it keeps.

export function onTick(): Action {
    const leader = bot.botMemory("leader");
    return leader === undefined ? idle() : bot.walk(leader.x, leader.y);
}
