// Every name a variable of its own: those an object's prototype has, `__proto__` among them, and a variable read
// before its value is set.

let early = valueOf;
let __proto__ = 1;
let constructor = [1];
let toString = "a";
const valueOf = 3;
const hasOwnProperty = [2, 3];

export function onTick(): Action {
    __proto__ += 1;
    if (__proto__ % 3 == 0) constructor = [...constructor, __proto__];
    toString = `${toString}${valueOf}`;
    if (toString.length > 6) toString = "b";
    if (bot.x > __proto__) return early == 3 ? done() : idle();
    return hasOwnProperty.includes(constructor.length) ? idle() : done();
}
