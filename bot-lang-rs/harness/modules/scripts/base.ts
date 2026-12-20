// Another script, whose scriptConfig main.ts starts from.

export const scriptConfig = {lab: {start: {x: 501, y: 456}}};

export function onTick(): Action {
    return idle();
}
