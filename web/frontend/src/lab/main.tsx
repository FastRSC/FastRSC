import {createRoot} from "react-dom/client";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import "@rsc-map-renderer/world3d/ui/tokens.css";
import "@rsc-map-renderer/world3d/ui/overlay.css";
import "../ui/ui.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";
import {browserFolder} from "./bots/folder.ts";
import {madeOverToExamples, withExamples} from "./bots/examples.ts";
import {SHIPPED} from "./bots/shippedSamples.ts";
import {API_VERSION, MIGRATIONS, migrate} from "./bots/lang/compiler.ts";
import {dismissUpgrade, undoUpgrade, upgradeStored} from "./bots/upgrade.ts";
import {STARTER} from "./bots/scriptSources.ts";
import {fetchMe, fetchRealms, type Me} from "../home/api";
import {boot} from "../home/boot";
import {REALMS, type Realm} from "./bots/lang/api.ts";
import {AccountFiles, idbKeep, memoryKeep, siteRemote} from "./bots/account.ts";
import {type Folder, revOf} from "./bots/folder.ts";
import {ReloadNotice} from "../ReloadNotice";

// The lab's pages: /lab/bots, the bot program builder, in the realms' worlds, each from its bake, on the signed-in
// user's files, kept in the browser and synced with their account; signed out, on the files this browser keeps.
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
const root = createRoot(rootElement);
const none = (why: string) => root.render(<p className="bl-none">{why}</p>);
if (location.pathname.replace(/\/$/, "") !== "/lab/bots") none("Not found");
else
    Promise.all([fetchRealms(), signedIn()]).then(
        async ([realms, me]) => {
            const roots: Partial<Record<Realm, string>> = {};
            for (const r of REALMS) {
                const found = realms.find((x) => x.key === r);
                if (found) roots[r] = found.root;
            }
            const first = REALMS.find((r) => roots[r] !== undefined);
            if (first === undefined) {
                none("No realm to run in");
                return;
            }
            setAssetRoot(roots[first] ?? "", true);
            madeOverToExamples(localStorage, SHIPPED, STARTER);
            const local = browserFolder(localStorage, new Map(), {api: API_VERSION});
            const notes = MIGRATIONS.map((m) => m.note);
            const upgraded = upgradeStored(localStorage, {version: API_VERSION, notes, migrate});
            const upgrade = upgraded && {
                ...upgraded,
                undo: () => undoUpgrade(localStorage, API_VERSION),
                dismiss: () => dismissUpgrade(localStorage),
            };
            const account = me ? await accountOf(me, local) : null;
            const folder = withExamples(account?.folder ?? local, STARTER);
            // The website brings the account's files to the bot API itself: the upgrade's notice is the browser's.
            root.render(
                <>
                    <BotsLab folder={folder} roots={roots} upgrade={account ? null : upgrade} account={account} />
                    <ReloadNotice />
                </>,
            );
        },
        () => none("No realm to run in"),
    );

/** Who is signed in: the page's boot block's, else the website's answer; no one when it has none. */
function signedIn(): Promise<Me | null> {
    const b = boot()?.me;
    if (b !== undefined) return Promise.resolve(b);
    return fetchMe().catch(() => null);
}

/**
 * The files of `me`'s account, kept in this browser for them alone (by their first login), with what the browser kept
 * signed out moved in: its files, its folders and its editor's state. Where the browser cannot keep them (no IndexedDB),
 * they are kept for the page alone, and the browser's own stay where they are.
 */
async function accountOf(me: Me, local: Folder): Promise<AccountFiles> {
    const first = [...me.user.logins].sort((a, b) => a.linkedMs - b.linkedMs).at(0);
    const id = revOf(first ? `${first.provider}:${first.subject}` : me.user.label);
    const key = `fastrsc.lab.account.${id}.`;
    const remote = siteRemote(API_VERSION);
    const account = await AccountFiles.open(idbKeep(`fastrsc.lab.${id}`), remote, {key}).catch(() => null);
    if (account === null) return AccountFiles.open(memoryKeep(), remote, {key});
    const l = await local.list();
    if (l.files.length === 0 && l.dirs.length === 0) return account;
    const texts = new Map<string, string>();
    for (const f of l.files) {
        const r = await local.read(f.path);
        if (r) texts.set(f.path, r.text);
    }
    await account.adopt(texts, l.dirs);
    for (const part of ["tabs", "run", "fleet", "open"]) {
        const v = localStorage.getItem(`${local.key}${part}`);
        if (v !== null && localStorage.getItem(`${key}${part}`) === null) localStorage.setItem(`${key}${part}`, v);
    }
    for (const top of new Set([...l.files.map((f) => f.path), ...l.dirs].map((p) => p.split("/")[0])))
        await local.remove(top);
    return account;
}
