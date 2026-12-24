import {lazy, Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react";
import {Tooltip} from "@rsc-map-renderer/world3d";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {PanelTabIcon} from "@rsc-map-renderer/livemap/PanelTabIcon.tsx";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {ALL_TRAITS} from "../../character/traits";
import {useItemFacts} from "../../itemFacts";
import {watchBotOnSite} from "../../live/mapLink";
import {isViewAsTab} from "../../viewAs";
import {fetchCharacter, type CharacterDetail, type Me, type Realm} from "../api";
import {useSite} from "../boot";
import {Panes, TABS, type Tab} from "../CharacterDetail";
import {PageIcon} from "../icons";
import {num} from "../numbers";
import {Popdown} from "../Popdown";
import {follow} from "../router";
import {SkFill} from "../Skeleton";
import {useOnce} from "../useData";
import {AssignForm, RunButtons, UpdateButton} from "./Actions";
import {LogList, StatusLines} from "./NoteViews";
import {StatePill} from "./StatePill";
import {
    NOTHING_WATCHED,
    botRows,
    statusShown,
    botsHref,
    fileOf,
    followAddress,
    labHref,
    liveDetail,
    memoryHref,
    varName,
    watchEvent,
    type BotLine,
    type LiveRecords,
    type Watched,
} from "./logic";
import {useHosted, useHostedLive} from "./useHosted";
import "./bots.css";

/** The world map, a chunk of its own. */
const EmbeddedMap = lazy(() => import("../../world/Embedded"));

/** How often the variables are asked for while they are shown: the watch's bound. */
const VARS_EVERY_MS = 1000;

/** The bot's watch on its realm's links while the page shows it: its follow's records and its `bot` events. */
function useWatch(realm: string, name: string): {live: LiveRecords | null; watched: Watched; askVars: () => void} {
    const key = `${realm}\n${name}`;
    const [state, setState] = useState<{key: string; live: LiveRecords | null; watched: Watched}>({
        key,
        live: null,
        watched: NOTHING_WATCHED,
    });
    const askRef = useRef<() => void>(() => undefined);
    useEffect(() => {
        const w = watchBotOnSite(
            realm,
            name,
            (s) =>
                setState((x) => {
                    const watched = x.key === key ? x.watched : NOTHING_WATCHED;
                    return {
                        key,
                        watched: s.kind === "refused" ? {...watched, denied: "Watch refused"} : watched,
                        live: s.kind === "shown" ? s.records : null,
                    };
                }),
            (d) =>
                setState((x) => ({
                    key,
                    live: x.key === key ? x.live : null,
                    watched: watchEvent(x.key === key ? x.watched : NOTHING_WATCHED, d),
                })),
        );
        askRef.current = () => w.askVars();
        return () => {
            askRef.current = () => undefined;
            w.end();
        };
    }, [key, realm, name]);
    const shown = state.key === key ? state : {live: null, watched: NOTHING_WATCHED};
    return {live: shown.live, watched: shown.watched, askVars: () => askRef.current()};
}

/** Whether `el` is on the screen, in a tab shown. */
function useShown(el: HTMLElement | null): boolean {
    const [on, setOn] = useState(false);
    const [visible, setVisible] = useState(() => document.visibilityState !== "hidden");
    useEffect(() => {
        const v = () => setVisible(document.visibilityState !== "hidden");
        document.addEventListener("visibilitychange", v);
        return () => document.removeEventListener("visibilitychange", v);
    }, []);
    useEffect(() => {
        if (!el) return;
        const o = new IntersectionObserver((e) => setOn(e.some((x) => x.isIntersecting)));
        o.observe(el);
        return () => o.disconnect();
    }, [el]);
    return on && visible;
}

const KIND_TAG: Record<BotLine["kind"], string> = {game: "", pm: "From", pmSent: "To", public: ""};

/** The bot's chat, the oldest first, kept at its newest line unless scrolled up. */
function ChatLog({lines}: {lines: readonly BotLine[]}) {
    const ref = useRef<HTMLDivElement>(null);
    const stuckRef = useRef(true);
    useLayoutEffect(() => {
        const el = ref.current;
        if (el && stuckRef.current) el.scrollTop = el.scrollHeight;
    }, [lines]);
    return (
        <div
            className="bt-chat"
            ref={ref}
            onScroll={(e) => {
                const el = e.currentTarget;
                stuckRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 8;
            }}
        >
            {lines.length === 0 && <div className="bt-none muted">—</div>}
            {lines.map((l, i) => (
                <div key={i} className={`bt-line ${l.kind}`}>
                    {KIND_TAG[l.kind] !== "" && <span className="bt-line-tag">{KIND_TAG[l.kind]}</span>}
                    {l.from !== "" && <b>{l.from}:</b>}
                    <span>{l.text}</span>
                </div>
            ))}
        </div>
    );
}

/** A value as the variables show it: a text as it is, anything else as JSON. */
function varText(v: unknown): string {
    if (typeof v === "string") return v;
    try {
        return JSON.stringify(v);
    } catch {
        return String(v);
    }
}

/** The script's variables, read-only, asked for at most once a second while they are on the screen. */
function Variables({vars, ask, running}: {vars: Record<string, unknown> | null; ask: () => void; running: boolean}) {
    const [el, setEl] = useState<HTMLElement | null>(null);
    const shown = useShown(el) && running;
    const askRef = useRef(ask);
    useEffect(() => {
        askRef.current = ask;
    });
    useEffect(() => {
        if (!shown) return;
        askRef.current();
        const t = setInterval(() => askRef.current(), VARS_EVERY_MS);
        return () => clearInterval(t);
    }, [shown]);
    const rows = useMemo(
        () =>
            Object.entries(vars ?? {})
                .map(([k, v]) => ({...varName(k), key: k, text: varText(v)}))
                .sort((a, b) => a.file.localeCompare(b.file) || a.name.localeCompare(b.name)),
        [vars],
    );
    return (
        <section className="card bt-vars" ref={setEl} aria-label="Variables">
            <h2 className="card-title">Variables</h2>
            {rows.length === 0 ? (
                <div className="bt-none muted">—</div>
            ) : (
                <div className="bt-var-rows">
                    {rows.map((r) => (
                        <div key={r.key} className="bt-var">
                            <span className="bt-var-name">
                                {r.name}
                                {r.file !== "" && <span className="muted"> {r.file}</span>}
                            </span>
                            <code className="bt-var-value">{r.text}</code>
                        </div>
                    ))}
                </div>
            )}
        </section>
    );
}

const TURN_LABEL = {ran: "Ran", satOut: "Sat out", late: "Late"} as const;

/**
 * A bot of the user's: its world's map following it, its tag marked, with a link to the full map pinned to it; its
 * state, CPU, script and actions; its panels (the world's records while it is shown, else its save's), its chat and its
 * variables.
 */
export function BotPage({me, realms, realm, name}: {me: Me; realms: readonly Realm[]; realm: string; name: string}) {
    const hosted = useHosted();
    useHostedLive(hosted, realm);
    const readOnly = isViewAsTab();
    const shownRealm = realms.find((r) => r.key === realm) ?? null;
    const row = useMemo(
        () =>
            botRows(me.user.accounts, hosted.bots ?? []).find(
                (r) => r.realm === realm && r.name.toLowerCase() === name.toLowerCase(),
            ) ?? null,
        [me.user.accounts, hosted.bots, realm, name],
    );
    const bot = row?.bot ?? null;
    const shownName = row?.name ?? name;
    const saved = useOnce(() => fetchCharacter(realm, shownName), row ? `${realm}\n${shownName}` : null);
    const {live, watched, askVars} = useWatch(realm, shownName);
    const [assigning, setAssigning] = useState(false);
    const [tab, setTab] = useState<Tab>("stats");
    const root = shownRealm?.root ?? null;
    useEffect(() => {
        if (root != null) setAssetRoot(root, true);
    }, [root]);
    const facts = useItemFacts(root);
    const skillCount = useSite()?.realms.find((r) => r.realm === realm)?.skills ?? 18;
    const traits = shownRealm?.client ?? ALL_TRAITS;
    const detail: CharacterDetail | null = saved.data ? liveDetail(saved.data, live) : null;
    const world = live?.world ?? watched.world ?? row?.online ?? bot?.world ?? shownRealm?.worlds.at(0) ?? null;
    const file = bot ? fileOf(hosted.scripts?.files, bot.entry) : null;
    const state = watched.state ?? (bot?.state === "starting" ? null : (bot?.state ?? null));
    const reason = state === "running" ? "" : watched.state != null ? watched.why : (bot?.reason ?? "");
    // A bot stopped, faulted or not yet in its world takes no turn.
    const cpu = state === "running" ? watched.cpu : null;
    // The watch's status while it has one, the one the bot last stopped with before.
    const note = watched.status
        ? {status: watched.status, templates: watched.templates}
        : statusShown(bot && bot.state !== "running" ? bot : null, null);

    if (hosted.bots != null && row == null) {
        return (
            <main className="st-page bt-page">
                <div className="page-head bt-head">
                    <BackLink realm={realm} />
                </div>
                <p className="st-empty muted">
                    No character {name} in {shownRealm?.name ?? realm}
                </p>
            </main>
        );
    }
    return (
        <main className="st-page bt-page bt-bot">
            <div className="page-head bt-head">
                <BackLink realm={realm} />
                <h1 className="bt-title">{shownName}</h1>
                <span className={`realm-tag ${realm}`}>{shownRealm?.name ?? realm}</span>
                {row && <StatePill row={{bot: bot && state ? {...bot, state} : bot}} />}
                {world != null && (live != null || row?.online != null) && (
                    <span className="online">
                        <span className="dot" />
                        <span className="num">W{world}</span>
                    </span>
                )}
                <span className="spacer" />
                <div className="bt-bot-acts">
                    {!readOnly && row && (
                        <Popdown
                            open={assigning && shownRealm != null}
                            onOpen={setAssigning}
                            label="Assign"
                            className={bot ? "" : "primary"}
                            trigger={
                                <>
                                    <PageIcon name="code" size={14} />
                                    Assign
                                </>
                            }
                        >
                            {shownRealm && (
                                <AssignForm
                                    realm={shownRealm}
                                    name={shownName}
                                    files={hosted.scripts?.files ?? null}
                                    initialEntry={bot?.entry ?? null}
                                    initialWorld={bot?.world ?? row.online}
                                    onDone={(b) => {
                                        hosted.patch(b.realm, b.character, b);
                                        setAssigning(false);
                                    }}
                                />
                            )}
                        </Popdown>
                    )}
                    {!readOnly && bot && (
                        <RunButtons
                            bot={bot}
                            compact={false}
                            onBot={(b) => hosted.patch(b.realm, b.character, b)}
                            onRemoved={() => hosted.patch(realm, shownName, null)}
                        />
                    )}
                    <a className="btn" href={memoryHref(realm, {kind: "bot", character: shownName})} onClick={follow}>
                        <PageIcon name="layers" size={14} />
                        Memory
                    </a>
                    {bot && (
                        <a className="btn" href={labHref(bot.entry)}>
                            <PageIcon name="external" size={14} />
                            Open in lab
                        </a>
                    )}
                </div>
            </div>
            {reason !== "" && (
                <div className={"bt-fault" + (state === "faulted" ? "" : " warn")} role="status">
                    <Icon name="alert" />
                    <span>{reason}</span>
                </div>
            )}
            {bot?.behind && (
                <div className="bt-fault warn bt-behind" role="status">
                    <Icon name="alert" />
                    <span>Runs an older version of its script</span>
                    {!readOnly && (
                        <UpdateButton bot={bot} compact={false} onBot={(b) => hosted.patch(b.realm, b.character, b)} />
                    )}
                </div>
            )}
            {watched.denied && (
                <div className="bt-fault warn" role="status">
                    <Icon name="alert" />
                    <span>{watched.denied}</span>
                </div>
            )}
            <div className="bt-grid">
                <div className="bt-main">
                    <section className="card bt-map cd-map">
                        {shownRealm && world != null && detail ? (
                            <BotMap
                                key={`${realm}\n${shownName}\n${world}`}
                                realms={realms}
                                realm={shownRealm}
                                world={world}
                                name={shownName}
                                at={{x: detail.x, z: detail.y}}
                            />
                        ) : (
                            <SkFill />
                        )}
                    </section>
                    <section className="card bt-status" aria-label="Bot">
                        <dl className="bt-facts">
                            <div>
                                <dt>Script</dt>
                                <dd className="bt-path">
                                    {bot ? (
                                        <a className="bt-link" href={labHref(bot.entry)}>
                                            {bot.entry}
                                        </a>
                                    ) : (
                                        <span className="muted">—</span>
                                    )}
                                    {file?.stuck && (
                                        <Tooltip content={file.stuck}>
                                            <span className="bt-tag warn">Stuck</span>
                                        </Tooltip>
                                    )}
                                </dd>
                            </div>
                            <div>
                                <dt>World</dt>
                                <dd className="num">{bot ? bot.world : "—"}</dd>
                            </div>
                            {cpu && (
                                <>
                                    <div>
                                        <dt>Turn</dt>
                                        <dd className={"bt-turn " + cpu.turn}>{TURN_LABEL[cpu.turn]}</dd>
                                    </div>
                                    <div>
                                        <dt>Taken</dt>
                                        <dd className="num">{num(cpu.taken)}</dd>
                                    </div>
                                    <div>
                                        <dt>Bucket</dt>
                                        <dd className="num">{num(cpu.bucket)}</dd>
                                    </div>
                                    {watched.tick != null && (
                                        <div>
                                            <dt>Tick</dt>
                                            <dd className="num">{num(watched.tick)}</dd>
                                        </div>
                                    )}
                                </>
                            )}
                        </dl>
                    </section>
                    <section className="card bt-note-card" aria-label="Status">
                        <h2 className="card-title">Status</h2>
                        <StatusLines status={note?.status ?? null} templates={note?.templates ?? null} />
                    </section>
                    <section className="card bt-chat-card" aria-label="Chat">
                        <h2 className="card-title">Chat</h2>
                        <ChatLog lines={watched.lines} />
                    </section>
                </div>
                <div className="bt-side">
                    <section className="card bt-panels cd">
                        <div className="cd-tabs" role="tablist" aria-label="Panels">
                            {TABS.map((t) => (
                                <button
                                    type="button"
                                    key={t.key}
                                    role="tab"
                                    aria-selected={tab === t.key}
                                    className={"cd-tab" + (tab === t.key ? " on" : "")}
                                    onClick={() => setTab(t.key)}
                                >
                                    <PanelTabIcon kind={t.key} box={18} />
                                    {t.label}
                                </button>
                            ))}
                        </div>
                        <div className="cd-panes">
                            <Panes
                                d={detail && facts ? detail : null}
                                tab={tab}
                                facts={facts}
                                skillCount={skillCount}
                                traits={traits}
                            />
                        </div>
                    </section>
                    <section className="card bt-log-card" aria-label="Log">
                        <h2 className="card-title">Log</h2>
                        <LogList entries={watched.log} templates={watched.templates} />
                    </section>
                    <Variables vars={watched.vars} ask={askVars} running={state === "running"} />
                </div>
            </div>
        </main>
    );
}

function BackLink({realm}: {realm: string}) {
    return (
        <a className="btn ghost icon" href={botsHref(realm)} onClick={follow} aria-label="Bots">
            <Icon name="back" />
        </a>
    );
}

/** The world's map following the bot, its tag marked, over where it was saved until its world shows it. */
function BotMap({
    realms,
    realm,
    world,
    name,
    at,
}: {
    realms: readonly Realm[];
    realm: Realm;
    world: number;
    name: string;
    at: {x: number; z: number};
}) {
    const [address] = useState(() => followAddress(world, name, at));
    const [camera] = useState(() => ({x: at.x, z: at.z, zoom: 40}));
    return (
        <>
            <Suspense fallback={<SkFill />}>
                <EmbeddedMap realms={realms} realm={realm} address={address} camera={camera} onTeleport={null} />
            </Suspense>
            <a className="btn surface cd-open" href={`/map?${followAddress(world, name, null).toString()}`}>
                <PageIcon name="map" />
                Map
            </a>
        </>
    );
}
