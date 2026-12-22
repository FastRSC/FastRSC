// bot.cpu's numbers, in CPU of about a microsecond.

export const scriptConfig: ScriptConfig = {};

const SPARE = 2;

export function onTick() {
    let k = 0;
    while (bot.cpu.remaining(30)) k += 1;
    if (!bot.cpu.remaining(168000)) return idle();
    if (bot.cpu.remaining((SPARE + 1) * 1000)) k += 1;
    if (bot.cpu.used() > 1500 || 24000 <= (bot.cpu.used())) return idle();
    const spent = (bot.cpu.used() / 1000) * 1000;
    // bot.cpu.remaining(5) in a comment is text.
    return k + spent > 0 ? idle() : done();
}
