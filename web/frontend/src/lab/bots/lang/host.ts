// `bot` and the commands, answered from the client's view: `bot`'s facts and those of what it sees as the view reads
// them, and each command as the packet it sends.

import type {ClientView, Fact, NumOp, Packet, Ref} from "../world.ts";
import type {CompareOp, Handle, Host, Value} from "./run.ts";

const text = (v: Value): string => (typeof v === "string" ? v : "");
const number = (v: Value): number => (typeof v === "number" ? v : NaN);

const isRef = (x: unknown): x is Ref => typeof x === "object" && x != null && "kind" in x && "id" in x;

/** A view's fact as a script's value: what it sees, as handles. */
function value(f: Fact): Value {
    if (Array.isArray(f)) return f.map((x: string | Ref) => (isRef(x) ? handle(x) : x));
    return isRef(f) ? handle(f) : f;
}

const handle = (r: Ref): Handle => ({handle: r.kind, of: r});

/** The combat styles, by the number the client sends. */
export const COMBAT_STYLES = ["Controlled", "Aggressive", "Accurate", "Defensive"];

/** What a command's argument refers to: something seen, or a slot. */
function refOf(v: Value, kinds: Ref["kind"][]): Ref | null {
    if (typeof v !== "object" || v === null || Array.isArray(v) || !("handle" in v) || !isRef(v.of)) return null;
    return kinds.includes(v.of.kind) && v.of.id >= 0 ? v.of : null;
}

/** A comparison as the view tests it. */
const OPS: Record<CompareOp, NumOp> = {"<": "<", "<=": "≤", "==": "=", "!=": "≠", ">=": "≥", ">": ">"};

export function hostOf(v: ClientView): Host {
    /** A command's packet, or why it cannot be sent: its target is not there. */
    const packet = (fn: string, a: Value[]): Packet | string => {
        const target = (kinds: Ref["kind"][], what: string, i = 0) => {
            const r = refOf(a[i], kinds);
            if (!r) return `no ${what}`;
            if (r.kind !== "slot" && v.of(r, "exists", null) !== true) return `the ${what} is gone`;
            if (r.kind === "slot" && v.of(r, "exists", null) !== true) return `no such item`;
            return r;
        };
        const on = <P extends Packet>(r: Ref | string, make: (r: Ref) => P): P | string =>
            typeof r === "string" ? r : make(r);
        switch (fn) {
            case "walk":
                return {k: "walk", x: number(a[0]), y: number(a[1])};
            case "interact":
            case "interact2":
                return on(target(["scenery", "wall", "npc"], "target"), (ref) => ({
                    k: "interact",
                    ref,
                    op: fn === "interact" ? 1 : 2,
                }));
            case "talkTo":
                return on(target(["npc"], "NPC"), (ref) => ({k: "talkTo", ref}));
            case "attack":
                return on(target(["npc"], "NPC"), (ref) => ({k: "attack", ref}));
            case "take":
                return on(target(["ground"], "ground item"), (ref) => ({k: "take", ref}));
            case "itemCommand":
            case "equip":
            case "unequip":
            case "drop":
                return on(target(["slot"], "item"), (ref) => ({k: fn, slot: ref.id}));
            case "answer":
                return {k: "answer", option: number(a[0])};
            case "withdraw":
            case "deposit":
                return {k: fn, item: text(a[0]), amount: number(a[1])};
            case "buy":
            case "sell":
                return {k: fn, item: text(a[0])};
            case "closeBank":
            case "closeShop":
            case "logout":
            case "idle":
                return {k: fn};
            case "stop":
                return {k: "stop", why: text(a[0])};
            case "use": {
                const item = target(["slot"], "item");
                if (typeof item === "string") return item;
                return on(target(["slot", "ground", "scenery", "wall", "npc", "player"], "target", 1), (r) => ({
                    k: "use",
                    slot: item.id,
                    on: r,
                }));
            }
            case "cast":
                if (a.length < 2) return {k: "cast", spell: text(a[0]), on: null};
                return on(target(["npc", "player", "slot", "ground", "scenery"], "target", 1), (r) => ({
                    k: "cast",
                    spell: text(a[0]),
                    on: r,
                }));
            case "prayerOn":
            case "prayerOff":
                return {k: "prayer", prayer: text(a[0]), on: fn === "prayerOn"};
            case "setCombatStyle": {
                const style = COMBAT_STYLES.indexOf(text(a[0]));
                return style < 0 ? "no such style" : {k: "combatStyle", style};
            }
            default:
                throw new Error(`command ${fn}`);
        }
    };

    const command = (fn: string, a: Value[]) => {
        const p = packet(fn, a);
        if (typeof p === "string") return {warn: p};
        return {packet: p, why: p.k === "idle" ? "idle" : describe(p, v)};
    };

    return {
        bot: (name, args) => value(v.me(name, args)),
        member: (on, name, args) => {
            if (!isRef(on.of)) throw new Error(`a ${on.handle}'s ${name}`);
            return value(v.of(on.of, name, args));
        },
        command,
        compare: (on, name, args, op, rhs) => {
            const r = on ? on.of : null;
            if (r !== null && !isRef(r)) return null;
            return v.test(r, name, args.length ? args : null, OPS[op], rhs);
        },
    };
}

/** A packet as the trace names it. */
function describe(p: Packet, v: ClientView): string {
    const text = (f: Fact) => (typeof f === "string" || typeof f === "number" ? String(f) : "");
    const where = (r: Ref) =>
        r.kind === "slot"
            ? text(v.of(r, "name", null))
            : `${text(v.of(r, "name", null))} (${text(v.of(r, "x", null))}, ${text(v.of(r, "y", null))})`;
    switch (p.k) {
        case "walk":
            return `to (${p.x}, ${p.y})`;
        case "interact":
            return `${text(v.of(p.ref, p.op === 1 ? "command1" : "command2", null))} ${where(p.ref)}`;
        case "talkTo":
        case "attack":
        case "take":
            return where(p.ref);
        case "itemCommand":
        case "equip":
        case "unequip":
        case "drop":
            return text(v.of({kind: "slot", id: p.slot}, "name", null));
        case "use":
            return `${text(v.of({kind: "slot", id: p.slot}, "name", null))} with ${where(p.on)}`;
        case "cast":
            return p.on ? `${p.spell} on ${where(p.on)}` : p.spell;
        case "prayer":
            return p.prayer;
        case "combatStyle":
            return COMBAT_STYLES[p.style];
        case "answer":
            return `option ${p.option}`;
        case "withdraw":
        case "deposit":
            return `${p.amount} ${p.item}`;
        case "buy":
        case "sell":
            return p.item;
        case "stop":
            return p.why;
        default:
            return "";
    }
}
