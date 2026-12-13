// A compiled script as JSON for another runtime of the language (bot-lang-rs): its globals and functions, and its
// scriptConfig, without the source. A number JSON has no form for (Infinity) is {"num": "Infinity"}.

import type {Compiled, ConfigValue} from "./ir.ts";

export function irJson(c: Compiled): string {
    // scriptConfig as a text of its own: no number of it is one the IR writes as {num}.
    const ir =
        c.config === undefined
            ? {globals: c.globals, fns: c.fns}
            : {globals: c.globals, fns: c.fns, config: JSON.stringify(c.config)};
    return JSON.stringify(ir, (_, v: unknown) =>
        typeof v === "number" && (!Number.isFinite(v) || Object.is(v, -0))
            ? {num: Object.is(v, -0) ? "-0" : String(v)}
            : v,
    );
}

/** What `irJson` wrote, read back. */
export function irOfJson(json: string, source: string): Compiled {
    const ir = JSON.parse(json, (_, v: unknown) =>
        typeof v === "object" && v !== null && "num" in v && Object.keys(v).length === 1 ? Number(v.num) : v,
    ) as Omit<Compiled, "source" | "config"> & {config?: string};
    return {
        source,
        globals: ir.globals,
        fns: Object.assign(Object.create(null) as Compiled["fns"], ir.fns),
        ...(ir.config === undefined ? {} : {config: JSON.parse(ir.config) as ConfigValue}),
    };
}
