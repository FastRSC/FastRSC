// A compiled program as JSON for another runtime of the language (bot-lang-rs): its files, globals and functions, and
// its scriptConfig, without the sources. A number JSON has no form for (Infinity) is {"num": "Infinity"}.

import type {Compiled, ConfigValue} from "./ir.ts";

export function irJson(c: Compiled): string {
    // scriptConfig as a text of its own: no number of it is one the IR writes as {num}.
    const ir = {
        files: c.files,
        globals: c.globals,
        fns: c.fns,
        main: c.main,
        ...(c.templates === undefined ? {} : {templates: c.templates}),
        ...(c.config === undefined ? {} : {config: JSON.stringify(c.config)}),
    };
    return JSON.stringify(ir, (_, v: unknown) =>
        typeof v === "number" && (!Number.isFinite(v) || Object.is(v, -0))
            ? {num: Object.is(v, -0) ? "-0" : String(v)}
            : v,
    );
}

/** What `irJson` wrote, read back; `sources` are its files'. */
export function irOfJson(json: string, sources: string[]): Compiled {
    const ir = JSON.parse(json, (_, v: unknown) =>
        typeof v === "object" && v !== null && "num" in v && Object.keys(v).length === 1 ? Number(v.num) : v,
    ) as Omit<Compiled, "sources" | "config"> & {config?: string};
    return {
        files: ir.files,
        sources,
        globals: ir.globals,
        fns: ir.fns,
        main: ir.main,
        ...(ir.templates === undefined ? {} : {templates: ir.templates}),
        ...(ir.config === undefined ? {} : {config: JSON.parse(ir.config) as ConfigValue}),
    };
}
