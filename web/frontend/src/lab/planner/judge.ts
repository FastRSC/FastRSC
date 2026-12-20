// What an account makes of the routes the hosted world knows between two tiles (routes.ts `readRoutes`): the order the
// panel lists them in, the route it gets, and whether the hosted planner's own route agrees. The walker's rule (its
// docs/routes-debug.md): the plan weighs what the first route in the list (lightest first) does whose needs the
// account meets and whose coins it carries; where the list is truncated and none fits, at least `completeTo`. A
// difference is a planner bug.

import type {KnownRoutes, PlannedRoute, RoutesVerdict} from "./routes.ts";

const OP_TRUE = 0;
const OP_FALSE = 1;
const OP_FACT = 2;
const OP_NOT_FACT = 3;
const OP_ALL = 4;
const OP_ANY = 5;

/** Whether a gate's program (the walker's gate.rs, postfix) holds for the facts' truths. */
export function gateHolds(program: readonly number[], truth: readonly boolean[]): boolean {
    const stack: boolean[] = [];
    for (let pc = 0; pc < program.length;) {
        const op = program[pc++];
        switch (op) {
            case OP_TRUE:
            case OP_FALSE:
                stack.push(op === OP_TRUE);
                break;
            case OP_FACT:
            case OP_NOT_FACT:
                stack.push((truth.at(program[pc++]) ?? false) === (op === OP_FACT));
                break;
            case OP_ALL:
            case OP_ANY: {
                const n = program[pc++];
                const args = stack.splice(stack.length - n, n);
                stack.push(op === OP_ALL ? args.every(Boolean) : args.some(Boolean));
                break;
            }
            default:
                throw new Error(`a gate's opcode ${String(op)}`);
        }
    }
    return stack.at(0) ?? true;
}

/**
 * The verdict on `known`, each route judged for the account (`KnownRoute.takes`), against `planned`, the hosted
 * planner's route for it (null for none): the routes it may take first, then the rest, each part lightest first.
 */
export function judge(known: Omit<KnownRoutes, "ms">, planned: PlannedRoute | null): RoutesVerdict {
    const {routes} = known;
    const taken = routes.flatMap((r, i) => (r.takes ? [i] : []));
    const rest = routes.flatMap((r, i) => (r.takes ? [] : [i]));
    const pick = taken.at(0) ?? null;
    let agrees: boolean;
    if (pick !== null) agrees = planned !== null && planned.weight === routes[pick].weight;
    else if (known.truncated && known.completeTo !== null)
        agrees = planned === null || planned.weight >= known.completeTo;
    else agrees = planned === null;
    return {order: [...taken, ...rest], pick, planned, agrees};
}
