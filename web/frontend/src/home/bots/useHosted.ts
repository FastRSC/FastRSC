import {useCallback, useEffect, useMemo, useState} from "react";
import {usePoll} from "../useData";
import {fetchHosted, fetchScripts, type HostedBot, type HostedList, type ScriptList} from "./api";
import type {NoteStatus, Templates} from "./notes.ts";
import {useBotsSource} from "./source";

const SCRIPTS_EVERY_MS = 20_000;
/** How long after a failed read of the bots it is asked again. */
const READ_AGAIN_MS = 4_000;

const keyOf = (realm: string, name: string) => `${realm}\n${name.toLowerCase()}`;

/** What an action's answer said of a bot, until its realm's bots come again: the bot, or none for one removed. */
interface Patch {
    bot: HostedBot | null;
    at: number;
}

/** A realm's bots as its JVM last sent them, and when they came. */
interface Pushed {
    list: HostedList;
    at: number;
}

export interface Hosted {
    /** The user's bots, null until the first answer; each action's answer in it at once. */
    bots: HostedBot[] | null;
    scripts: ScriptList | null;
    /** An action's answer of the bot of `realm` and `name`, shown at once: the bot, null for removed. */
    patch(realm: string, name: string, bot: HostedBot | null): void;
    /** Realm `realm`'s bots as its JVM sent them, which stand for the realm's from then on. */
    pushed: (realm: string, list: HostedList) => void;
    /** Each running bot's status as its JVM sends it while the list is shown, by {@link liveKey}. */
    statuses: ReadonlyMap<string, LiveStatus>;
    /** A `botStatus` event of realm `realm` taken in. */
    statusOf: (realm: string, data: unknown) => void;
}

/** A running bot's status as its JVM last sent it, with its program's templates. */
export interface LiveStatus {
    status: NoteStatus | null;
    templates: Templates | null;
}

/** A bot's key among the live statuses: its realm and its character's name as the JVM folds it. */
export const liveKey = (realm: string, name: string): string => `${realm}\n${name.toLowerCase().replace(/_/g, " ")}`;

/**
 * The user's bots, read once and then kept as each realm watched ({@link useHostedLive}) sends them; and the user's
 * script files, polled while shown.
 */
export function useHosted(): Hosted {
    const [read, setRead] = useState<{list: HostedList; at: number} | null>(null);
    useEffect(() => {
        let live = true;
        let timer: ReturnType<typeof setTimeout> | undefined;
        const ask = () => {
            const at = Date.now();
            fetchHosted().then(
                (list) => {
                    if (live) setRead({list, at});
                },
                () => {
                    if (live) timer = setTimeout(ask, READ_AGAIN_MS);
                },
            );
        };
        ask();
        return () => {
            live = false;
            clearTimeout(timer);
        };
    }, []);
    const scripts = usePoll(fetchScripts, SCRIPTS_EVERY_MS);
    const [patches, setPatches] = useState<ReadonlyMap<string, Patch>>(() => new Map());
    const [realms, setRealms] = useState<ReadonlyMap<string, Pushed>>(() => new Map());
    const patch = useCallback((realm: string, name: string, bot: HostedBot | null) => {
        setPatches((p) => new Map(p).set(keyOf(realm, name), {bot, at: Date.now()}));
    }, []);
    const pushed = useCallback((realm: string, list: HostedList) => {
        setRealms((r) => new Map(r).set(realm, {list, at: Date.now()}));
    }, []);
    const [statuses, setStatuses] = useState<ReadonlyMap<string, LiveStatus>>(() => new Map());
    const statusOf = useCallback((realm: string, data: unknown) => {
        if (data == null || typeof data !== "object") return;
        const d = data as {name?: string; status?: NoteStatus | null; templates?: Templates};
        if (typeof d.name !== "string") return;
        const key = liveKey(realm, d.name);
        setStatuses((m) => {
            const was = m.get(key);
            return new Map(m).set(key, {
                status: d.status !== undefined ? d.status : (was?.status ?? null),
                templates: d.templates ?? was?.templates ?? null,
            });
        });
    }, []);
    const bots = useMemo(() => {
        if (!read) return null;
        const readAt = read.at;
        const out = new Map<string, HostedBot>();
        for (const b of read.list.bots) {
            const p = realms.get(b.realm);
            if (!p || p.at < readAt) out.set(keyOf(b.realm, b.character), b);
        }
        for (const [realm, p] of realms) {
            if (p.at < readAt) continue;
            for (const b of p.list.bots) out.set(keyOf(realm, b.character), b);
        }
        for (const [k, p] of patches) {
            const realm = k.slice(0, k.indexOf("\n"));
            if (p.at <= Math.max(readAt, realms.get(realm)?.at ?? -Infinity)) continue;
            if (p.bot) out.set(k, p.bot);
            else out.delete(k);
        }
        return [...out.values()];
    }, [read, realms, patches]);
    return {bots, scripts, patch, pushed, statuses, statusOf};
}

/** Realm `realm`'s bots kept live in `hosted` while it is shown: its JVM sends them at each change. */
export function useHostedLive(hosted: Hosted, realm: string | null): void {
    const {pushed, statusOf} = hosted;
    const {watchHosted} = useBotsSource();
    useEffect(() => {
        if (realm == null) return;
        return watchHosted(realm, (d, e) => {
            if (e === "botStatus") statusOf(realm, d);
            else if (d != null && typeof d === "object" && Array.isArray((d as HostedList).bots))
                pushed(realm, d as HostedList);
        });
    }, [realm, pushed, statusOf, watchHosted]);
}
