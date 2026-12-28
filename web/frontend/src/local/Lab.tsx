import {useEffect, useState, type ReactNode} from "react";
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
    return <BotsLab folder={folder} roots={roots} local={{bar, does: RUN}} />;
}
