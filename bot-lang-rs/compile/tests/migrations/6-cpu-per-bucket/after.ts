// bot.cpu's numbers, in CPU of a bucket of 336,000.

export const scriptConfig: ScriptConfig = {};

const SPARE = 2000;

export function onTick() {
    let k = 0;
    while (bot.cpu.remaining(90)) k += 1;
    if (!bot.cpu.remaining(500000)) return idle();
    if (bot.cpu.remaining((SPARE + 1000) * 1000000 / 336000)) k += 1;
    if (bot.cpu.used() > 4465 || 71429 <= (bot.cpu.used())) return idle();
    const spent = (bot.cpu.used() * 336000 / 1000000) / 336000;
    // bot.cpu.remaining(5) in a comment is text.
    return k + spent > 0 ? idle() : done();
}
