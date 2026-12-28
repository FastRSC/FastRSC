import {createContext, use, useEffect, useMemo, useState, type ReactNode} from "react";
import type {SyncState} from "../lab/bots/account.ts";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {ApiError, fetchRealms} from "../home/api";
import type {BotAct} from "../home/bots/UseOnBot";
import {BotsLab} from "../lab/bots/BotsLab";
import {withExamples} from "../lab/bots/examples.ts";
import {diskFolder} from "../lab/bots/folder.ts";
import {REALMS, type Realm} from "../lab/bots/lang/api.ts";
import {STARTER} from "../lab/bots/scriptSources.ts";

/** The engine's scripts folder, its API's base (bot-lang-rs/engine/src/selfhosted/folder.rs). */
export const FOLDER = "/api/folder/";

/** How often the page asks the engine for the folder's sync and its scripts' bot API versions. */
const ASK_EVERY_MS = 1000;

/** The folder's sync as `GET /bots` gives it (fastrsc_cli::lab::sync's `Shown`). */
interface EngineSync {
    state: "on" | "off" | "waiting" | "signed out";
    conflicts: {path: string; copy: string}[];
    local: {path: string; why: string}[];
}

/** The engine's sync as the lab's tree says one: null while off. */
export function syncOf(s: EngineSync | null): SyncState | null {
    if (s === null || s.state === "off") return null;
    return {
        state: s.state === "on" ? "synced" : s.state === "waiting" ? "offline" : "out",
        pending: new Set(),
        refused: new Map(s.local.map((l) => [l.path, l.why])),
        conflicts: s.conflicts,
    };
}

/** The folder's sync and its files of an earlier bot API, as the engine has them now. */
function useEngineFolder(): {sync: SyncState | null; versions: Versions} {
    const [sync, setSync] = useState<SyncState | null>(null);
    const [earlier, setEarlier] = useState<ReadonlyMap<string, number>>(() => new Map());
    const [asked, setAsked] = useState(0);
    useEffect(() => {
        let ended = false;
        const ask = async () => {
            try {
                const [bots, apis] = await Promise.all([fetch("/bots"), fetch(`${FOLDER}apis`)]);
                if (ended) return;
                if (bots.ok) setSync(syncOf(((await bots.json()) as {sync: EngineSync | null}).sync));
                if (apis.ok) {
                    const a = (await apis.json()) as {earlier: Record<string, number>};
                    setEarlier(new Map(Object.entries(a.earlier)));
                }
            } catch {
                // The engine out of reach: asked again.
            }
        };
        void ask();
        const timer = setInterval(() => void ask(), ASK_EVERY_MS);
        return () => {
            ended = true;
            clearInterval(timer);
        };
    }, [asked]);
    const versions = useMemo(() => ({earlier, again: () => setAsked((n) => n + 1)}), [earlier]);
    return {sync, versions};
}

/** The engine's Update file (folder.rs `update`): `path` rewritten for its bot API; why not, else null. */
async function updateFile(path: string): Promise<string | null> {
    const r = await fetch(`${FOLDER}update`, {
        method: "POST",
        headers: {"content-type": "application/json"},
        body: JSON.stringify({path}),
    });
    return r.ok ? null : await r.text();
}

/** The folder's files of an earlier bot API, and the engine asked again for them. */
interface Versions {
    earlier: ReadonlyMap<string, number>;
    again: () => void;
}

const EarlierContext = createContext<Versions>({
    earlier: new Map(),
    again: () => undefined,
});

/** The file shown, where it is of an earlier bot API: Update file, and why it could not be. */
function UpdateFile({
    path,
    before,
    after,
}: {
    path: string | null;
    before: () => Promise<void>;
    after: () => Promise<void>;
}) {
    const {earlier, again} = use(EarlierContext);
    const [why, setWhy] = useState<{path: string; why: string} | null>(null);
    const [busy, setBusy] = useState(false);
    if (path === null || !earlier.has(path)) return null;
    return (
        <div className="bl-conflict bl-upgrade" role="status">
            <span>Written for an earlier bot API</span>
            <button
                type="button"
                disabled={busy}
                onClick={() => {
                    setBusy(true);
                    void before()
                        .then(() => updateFile(path))
                        .then(async (w) => {
                            setWhy(w === null ? null : {path, why: w});
                            again();
                            await after();
                        })
                        .finally(() => setBusy(false));
                }}
            >
                Update file
            </button>
            {why?.path === path && <span className="bl-upgrade-stuck">Not updated: {why.why}</span>}
        </div>
    );
}

/** The control API's run (bot-lang-rs/engine/src/selfhosted/control.rs): the character's bot runs `entry` on `world`. */
export async function runOnMachine(realm: string, character: string, entry: string, world: number) {
    let r: Response;
    try {
        r = await fetch("/bots/run", {
            method: "POST",
            headers: {"content-type": "application/json"},
            body: JSON.stringify({character, realm, world, script: entry}),
        });
    } catch (e) {
        throw new ApiError(0, "unreachable", String(e));
    }
    if (!r.ok) {
        const b = (await r.json().catch(() => ({}))) as {error?: string; message?: string};
        throw new ApiError(r.status, b.error ?? "", b.message ?? `/bots/run → ${String(r.status)}`);
    }
    return {realm, character};
}

const RUN: BotAct = {label: "Run on my machine", confirm: (name) => `Run on ${name}`, act: runOnMachine};

/** The lab on the engine's scripts folder, in the realms the engine runs, with Run on my machine. */
export default function Lab({bar}: {bar: ReactNode}) {
    const [roots, setRoots] = useState<Partial<Record<Realm, string>> | null>(null);
    const [folder] = useState(() => withExamples(diskFolder(FOLDER), STARTER));
    const {sync, versions} = useEngineFolder();
    useEffect(() => {
        void fetchRealms().then((realms) => {
            const r: Partial<Record<Realm, string>> = {};
            for (const key of REALMS) if (realms.some((x) => x.key === key)) r[key] = "";
            setAssetRoot("", true);
            setRoots(r);
        });
    }, []);
    if (roots === null) return null;
    if (Object.keys(roots).length === 0) return <p className="bl-none">No realm to run in</p>;
    return (
        <EarlierContext value={versions}>
            <BotsLab folder={folder} roots={roots} local={{bar, does: RUN, sync, Notice: UpdateFile}} />
        </EarlierContext>
    );
}
