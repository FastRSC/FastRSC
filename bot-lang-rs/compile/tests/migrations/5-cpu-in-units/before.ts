// bot.cpu's numbers, in CPU of about a microsecond.

export const scriptConfig: ScriptConfig = {};

const SPARE = 2;

export function onTick() {
    let k = 0;
    while (bot.cpu.remaining(0.03)) k += 1;
    if (!bot.cpu.remaining(168)) return idle();
    if (bot.cpu.remaining(SPARE + 1)) k += 1;
    if (bot.cpu.used() > 1.5 || 24 <= (bot.cpu.used())) return idle();
    const spent = bot.cpu.used() * 1000;
    // bot.cpu.remaining(5) in a comment is text.
    return k + spent > 0 ? idle() : done();
}
