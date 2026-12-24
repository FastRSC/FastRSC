import {useEffect, useMemo, useRef, useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import {ApiError, type Realm} from "../api";
import {PageIcon} from "../icons";
import {num} from "../numbers";
import {RealmSwitch} from "../RealmSwitch";
import {follow} from "../router";
import {Sk} from "../Skeleton";
import {usePoll} from "../useData";
import {isViewAsTab} from "../../viewAs";
import {editStore, fetchStores, readStore, type MemEdit, type StoreListed, type StoreRef, type StoreShown} from "./api";
import {CLEAR, botHref, botsHref, fullness, memoryHref, sameStore, sizeOf, storeExpr, storeLabel} from "./logic";
import {MemoryTree} from "./MemoryTree";
import "./bots.css";

const STORES_EVERY_MS = 10_000;

/** A note over the store: what an edit or a read came to. */
type Note = {kind: "bad" | "warn"; text: string} | null;

/** An answer's refusal as the store's note: a limit, unavailable or a rate. */
function noteOf(e: unknown): Note {
    if (e instanceof ApiError) {
        if (e.status === 0) return {kind: "warn", text: "No answer: try again"};
        if (e.code === "unavailable" || e.code === "timeout" || e.status === 429) {
            return {kind: "warn", text: e.message};
        }
        return {kind: "bad", text: e.message};
    }
    return {kind: "bad", text: String(e)};
}

/** How full a store is: its bytes against its cap, and a bar. */
function Fill({kept, cap}: {kept: number; cap: number}) {
    const pct = fullness(kept, cap);
    return (
        <span className={"mm-fill" + (pct >= 90 ? " high" : "")}>
            <span className="mm-bar" aria-hidden>
                <i style={{width: `${pct}%`}} />
            </span>
            <span className="num mm-bytes">
                {num(kept)} / {num(cap)} B
            </span>
        </span>
    );
}

/** The cap a listed store is held to. */
const capOf = (s: StoreListed, l: {memoryMost: number; sharedMost: number}) =>
    s.kind === "bot" ? l.memoryMost : l.sharedMost;

/**
 * The user's kept memory in a realm: their `bot.userMemory`, each world's `bot.worldMemory` and each bot's `bot.memory`,
 * one opened (`?store=`) as a tree; each change sent as it is made, and made to the store as it is then. Read-only under
 * View as.
 */
export function Memory({realms, realm, store}: {realms: readonly Realm[]; realm: string; store: StoreRef | null}) {
    const readOnly = isViewAsTab();
    const listed = usePoll(() => fetchStores(realm), STORES_EVERY_MS, realm);
    const [q, setQ] = useState("");
    const chosen: StoreRef = store ?? {kind: "user"};
    const chosenKey = `${realm}\n${JSON.stringify(chosen)}`;
    const [shown, setShown] = useState<{key: string; store: StoreShown} | null>(null);
    const [note, setNote] = useState<{key: string; note: Note} | null>(null);
    const [busy, setBusy] = useState(false);
    const [asking, setAsking] = useState(false);
    const [reads, setReads] = useState(0);
    const keyRef = useRef(chosenKey);
    useEffect(() => {
        keyRef.current = chosenKey;
    });
    useEffect(() => {
        let alive = true;
        readStore(realm, chosen).then(
            (s) => alive && setShown({key: chosenKey, store: s}),
            (e: unknown) => alive && setNote({key: chosenKey, note: noteOf(e)}),
        );
        return () => {
            alive = false;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the store by its key
    }, [chosenKey, reads]);
    useEffect(() => {
        if (!asking) return;
        const t = setTimeout(() => setAsking(false), 4000);
        return () => clearTimeout(t);
    }, [asking]);
    const current = shown?.key === chosenKey ? shown.store : null;
    const shownNote = note?.key === chosenKey ? note.note : null;
    const valueMost = listed?.valueMost ?? 0;

    const send = (edits: MemEdit[]) => {
        if (!current || busy) return;
        const key = chosenKey;
        setBusy(true);
        setNote(null);
        editStore(realm, chosen, edits).then(
            (s) => {
                setBusy(false);
                if (keyRef.current === key) setShown({key, store: s});
            },
            (e: unknown) => {
                setBusy(false);
                if (keyRef.current !== key) return;
                setNote({key, note: noteOf(e)});
            },
        );
    };

    const groups = useMemo(() => {
        const all = listed?.stores ?? [];
        const needle = q.trim().toLowerCase();
        return {
            user: all.filter((s) => s.kind === "user"),
            world: all.filter((s) => s.kind === "world"),
            bot: all.filter((s) => s.kind === "bot" && (needle === "" || s.character.toLowerCase().includes(needle))),
            bots: all.filter((s) => s.kind === "bot").length,
        };
    }, [listed, q]);

    const item = (s: StoreListed) => {
        const on = sameStore(s, chosen);
        return (
            <a
                key={JSON.stringify(s)}
                className={"mm-store" + (on ? " on" : "")}
                aria-current={on ? "true" : undefined}
                href={memoryHref(realm, s)}
                onClick={follow}
            >
                <span className="mm-store-name">{storeLabel(s)}</span>
                <span className="num mm-store-bytes muted">{s.bytes > 0 ? `${num(s.bytes)} B` : "—"}</span>
                {listed && (
                    <span className="mm-store-bar" aria-hidden>
                        <i style={{width: `${fullness(s.bytes, capOf(s, listed))}%`}} />
                    </span>
                )}
            </a>
        );
    };

    return (
        <main className="st-page bt-page mm-page">
            <div className="page-head bt-head">
                <a className="btn ghost icon" href={botsHref(realm)} onClick={follow} aria-label="Bots">
                    <Icon name="back" />
                </a>
                <h1>
                    <PageIcon name="layers" /> Memory
                </h1>
                {realms.length > 1 && <RealmSwitch realms={realms} shown={realm} href={(r) => memoryHref(r, null)} />}
            </div>
            <div className="mm-split">
                <nav className="card mm-stores" aria-label="Stores">
                    {listed == null ? (
                        Array.from({length: 6}, (_, i) => (
                            <span key={i} className="mm-store" aria-hidden>
                                <Sk w={60 + ((i * 29) % 50)} />
                            </span>
                        ))
                    ) : (
                        <>
                            {groups.user.map(item)}
                            {groups.world.length > 0 && <div className="mm-sep">Worlds</div>}
                            {groups.world.map(item)}
                            {groups.bots > 0 && <div className="mm-sep">Bots</div>}
                            {groups.bots > 8 && (
                                <label className="field mm-find">
                                    <Icon name="search" />
                                    <ClearableInput
                                        value={q}
                                        aria-label="Bot"
                                        placeholder="Bot"
                                        spellCheck={false}
                                        autoComplete="off"
                                        onChange={(e) => setQ(e.target.value)}
                                    />
                                </label>
                            )}
                            {groups.bot.map(item)}
                        </>
                    )}
                </nav>
                <section className="card mm-store-card" aria-label={storeLabel(chosen)}>
                    <div className="mm-head">
                        <div className="mm-title">
                            <h2>{storeLabel(chosen)}</h2>
                            <code className="mm-expr">{storeExpr(chosen)}</code>
                            {current?.live && (
                                <span className="bt-state running">
                                    <span className="bt-dot" />
                                    Live
                                </span>
                            )}
                            {chosen.kind === "bot" && (
                                <a className="bt-link" href={botHref(realm, chosen.character)} onClick={follow}>
                                    Bot
                                </a>
                            )}
                        </div>
                        <span className="spacer" />
                        {current && <Fill kept={current.kept} cap={current.cap} />}
                        <button
                            type="button"
                            className="btn sm ghost icon"
                            aria-label="Read again"
                            disabled={busy}
                            onClick={() => {
                                setNote(null);
                                setReads((n) => n + 1);
                            }}
                        >
                            <ReloadIcon />
                        </button>
                        {!readOnly && current && (
                            <button
                                type="button"
                                className={"btn sm" + (asking ? " danger" : " ghost")}
                                disabled={busy || sizeOf(current.tree) === 0}
                                onClick={() => {
                                    if (!asking) {
                                        setAsking(true);
                                        return;
                                    }
                                    setAsking(false);
                                    send([CLEAR]);
                                }}
                            >
                                {asking ? "Clear?" : "Clear"}
                            </button>
                        )}
                    </div>
                    {shownNote && (
                        <div className={`mm-note ${shownNote.kind}`} role="status">
                            <Icon name="alert" />
                            {shownNote.text}
                        </div>
                    )}
                    {current ? (
                        <MemoryTree
                            key={chosenKey}
                            tree={current.tree}
                            busy={busy}
                            valueMost={valueMost}
                            onEdit={readOnly ? null : (e) => send([e])}
                        />
                    ) : (
                        !shownNote && (
                            <div className="mt-tree" aria-hidden>
                                {Array.from({length: 7}, (_, i) => (
                                    <div key={i} className="mt-row" style={{paddingLeft: 8 + (i % 3) * 18}}>
                                        <Sk w={70 + ((i * 41) % 90)} />
                                    </div>
                                ))}
                            </div>
                        )
                    )}
                </section>
            </div>
        </main>
    );
}

function ReloadIcon() {
    return (
        <svg className="ov-i" width={14} height={14} viewBox="0 0 16 16" aria-hidden>
            <path
                d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3"
                fill="none"
                stroke="currentColor"
                strokeWidth={1.5}
                strokeLinecap="round"
                strokeLinejoin="round"
            />
        </svg>
    );
}
