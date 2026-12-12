// Where the lab's scripts come from: its templates, or a folder of a person's own that `fastrsc run` serves.

import {SCRIPT_TEMPLATES} from "./scriptSources.ts";

export interface Folder {
    /** The scripts are edited in the page; else elsewhere, and read-only here. */
    editable: boolean;
    /** The scripts by name, and the one to open first. */
    list(): Promise<{names: string[]; open: string | null}>;
    read(name: string): Promise<string>;
    /** Calls `changed` with each script that changed, or null when the list did; returns the stop. */
    watch(changed: (name: string | null) => void): () => void;
    /** The script now open, for the next visit. */
    opened(name: string): void;
}

/** The lab's own templates, edited in the page. */
export const TEMPLATES: Folder = {
    editable: true,
    list: () => Promise.resolve({names: Object.keys(SCRIPT_TEMPLATES), open: null}),
    read: (name) => Promise.resolve(SCRIPT_TEMPLATES[name]),
    watch: () => () => undefined,
    opened: () => undefined,
};

/** The folder `fastrsc run` serves: its scripts at /scripts, their changes as server-sent events at /events. */
export function servedFolder(): Folder {
    const fetchOk = async (url: string) => {
        const r = await fetch(url);
        if (!r.ok) throw new Error(`${url}: ${String(r.status)} ${await r.text()}`);
        return r;
    };
    return {
        editable: false,
        async list() {
            const r = (await (await fetchOk("/scripts")).json()) as {names: string[]; open: string | null};
            const asked = new URLSearchParams(location.search).get("script");
            return {names: r.names, open: asked != null && r.names.includes(asked) ? asked : r.open};
        },
        read: async (name) => (await fetchOk(`/scripts/${encodeURIComponent(name)}`)).text(),
        watch(changed) {
            const events = new EventSource("/events");
            events.addEventListener("changed", (e: MessageEvent<string>) => changed(e.data === "" ? null : e.data));
            return () => events.close();
        },
        opened(name) {
            const url = new URL(location.href);
            url.searchParams.set("script", name);
            history.replaceState(null, "", url);
        },
    };
}
