import {useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {Tooltip} from "@rsc-map-renderer/world3d";
import {ago, lasted, sortClick, type Sort} from "../home/logic";
import {PhoneSort, SortHead} from "../home/SortHead";
import {num} from "../home/numbers";
import {PageIcon} from "../home/icons";
import {boot} from "../home/boot";
import {useNow, useOnce} from "../home/useData";
import {ApiError, type Realm} from "../home/api";
import {RealmSwitch} from "../home/RealmSwitch";
import {follow, navigate} from "../home/router";
import {LOG_IN_WITH} from "../home/content";
import {startViewAsTab} from "../viewAs";
import {
    ban,
    banRelated,
    deleteLogin,
    fetchActivity,
    fetchPlayer,
    fetchSessions,
    kick,
    mute,
    muteRelated,
    setRank,
    viewAs,
    type Player as PlayerData,
    type PlayerAccount,
    type SessionPage,
} from "./api";
import {ActionRows, actionPage, Failed, firstToCome, More, usePages, when} from "./common";
import {CHARACTER_COLS, HeaderToCome, RowsToCome, sanctionsOf, SESSION_COLS} from "./toCome";
import {
    accountColumns,
    ACCOUNTS_FIRST,
    ACTION_COLUMNS,
    ACTIONS_FIRST,
    characterHref,
    customMinutes,
    durations,
    forGood,
    givableGroups,
    isMod,
    maySanction,
    playerHref,
    sessionColumns,
    SESSIONS_FIRST,
    sortAccounts,
    until,
    type ActionSort,
    type SessionSort,
} from "./logic";

/**
 * What the viewer may do to the user: ban, mute, lift a ban, kick their characters online, ban those related, view the
 * website as them, and delete them, a test login.
 */
interface Powers {
    ban: boolean;
    banRelated: boolean;
    mute: boolean;
    unban: boolean;
    kick: boolean;
    viewAs: boolean;
    remove: boolean;
}

/**
 * View as: a new tab signed in as the user, its session that tab's alone. The tab is opened at the click, while the
 * browser lets a page open one, and sent home once the session is made.
 */
function ViewAs({p}: {p: PlayerData}) {
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    return (
        <>
            <Problem error={state.error} />
            <button
                type="button"
                className="btn sm"
                disabled={state.busy}
                onClick={() => {
                    const tab = window.open("about:blank", "_blank");
                    if (tab == null) {
                        setState({busy: false, error: new ApiError(0, "blocked", "the browser blocked the new tab")});
                        return;
                    }
                    setState({busy: true, error: null});
                    viewAs(p.handle).then(
                        (s) => {
                            startViewAsTab(tab, s.token);
                            setState({busy: false, error: null});
                        },
                        (err: unknown) => {
                            tab.close();
                            setState({busy: false, error: err});
                        },
                    );
                }}
            >
                View as
            </button>
        </>
    );
}

/** Delete, for a test login: clicked, it turns into Confirm in its place; confirmed, the logins' list. */
function Delete({p}: {p: PlayerData}) {
    const [state, setState] = useState<{asked: boolean; busy: boolean; error: unknown}>({
        asked: false,
        busy: false,
        error: null,
    });
    return (
        <>
            <Problem error={state.error} />
            <button
                type="button"
                className={state.asked ? "btn sm danger" : "btn sm"}
                disabled={state.busy}
                onBlur={() => setState((s) => (s.busy ? s : {...s, asked: false}))}
                onKeyDown={(e) => {
                    if (e.key === "Escape") setState((s) => ({...s, asked: false}));
                }}
                onClick={() => {
                    if (!state.asked) {
                        setState({asked: true, busy: false, error: null});
                        return;
                    }
                    setState({asked: true, busy: true, error: null});
                    deleteLogin(p.handle).then(
                        () => navigate("/staff/logins"),
                        (err: unknown) => setState({asked: false, busy: false, error: err}),
                    );
                }}
            >
                {state.asked ? "Confirm" : "Delete"}
            </button>
        </>
    );
}

/** Kick, for a user with characters online: each of them kicked where it plays. */
function Kick({p, onSet}: {p: PlayerData; onSet: () => void}) {
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    return (
        <>
            <Problem error={state.error} />
            <button
                type="button"
                className="btn sm"
                disabled={state.busy}
                onClick={() => {
                    setState({busy: true, error: null});
                    kick(p.handle).then(
                        () => {
                            setState({busy: false, error: null});
                            onSet();
                        },
                        (err: unknown) => setState({busy: false, error: err}),
                    );
                }}
            >
                Kick
            </button>
        </>
    );
}

/**
 * A change refused or failed, as the page says it; one that needs a fresh sign-in (`step_up`) with the providers' sign-in
 * links, back to this page.
 */
export function Problem({error}: {error: unknown}) {
    if (error == null) return null;
    const text = error instanceof ApiError ? error.message : "not set";
    const stepUp = error instanceof ApiError && error.code === "step_up";
    const back = location.pathname + location.search;
    return (
        <>
            <span className="st-error">{text}</span>
            {stepUp &&
                (boot()?.site?.providers ?? []).map((p) => (
                    <a key={p.id} className="btn sm" href={`${p.start}?return=${encodeURIComponent(back)}`}>
                        {LOG_IN_WITH(p.name)}
                    </a>
                ))}
        </>
    );
}

/** The ban and the mutes in force, each with its Lift where the viewer may lift it. */
function Sanctions({p, now, powers, onSet}: {p: PlayerData; now: number; powers: Powers; onSet: () => void}) {
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    const muted = until(p.muteExpires, now) != null;
    const all = [
        {kind: "Banned", end: until(p.bannedUntil, now), lift: powers.unban ? () => ban(p.handle, 0, "") : null},
        {
            kind: "Muted",
            end: until(p.muteExpires, now),
            lift: powers.mute ? () => mute(p.handle, 0, false, false, "", false) : null,
        },
        {
            kind: "Global mute",
            end: until(p.globalMute, now),
            lift: powers.mute && !muted ? () => mute(p.handle, 0, true, false, "", false) : null,
        },
    ].filter((s) => s.end != null);
    const lift = (run: () => Promise<unknown>) => {
        setState({busy: true, error: null});
        run().then(
            () => {
                setState({busy: false, error: null});
                onSet();
            },
            (err: unknown) => setState({busy: false, error: err}),
        );
    };
    return (
        <>
            {all.map((s) => (
                <div key={s.kind} className="sanction">
                    <Icon name="alert" />
                    <b>{s.kind}</b>
                    <span className="num">{s.end?.forGood ? "for good" : `until ${when(s.end?.at ?? 0)}`}</span>
                    {s.lift && (
                        <>
                            <span className="spacer" />
                            <button
                                type="button"
                                className="btn sm"
                                disabled={state.busy}
                                onClick={() => s.lift && lift(s.lift)}
                            >
                                Lift
                            </button>
                        </>
                    )}
                </div>
            ))}
            <Problem error={state.error} />
        </>
    );
}

type Act = "mute" | "gmute" | "ban";

/** The length choice that takes a number of minutes typed, Moderator's and up. */
const CUSTOM = "custom";

/**
 * A ban or a mute given: its length (a custom number of minutes from Moderator up), a reason, shadow for a mute its
 * player is not told of, related for every user sharing an address with this one (`::banall`, `::muteall`, which may
 * lift too), then Mute, Global mute or Ban as the viewer may. A longer mute in force is overwritten only by asking again,
 * and anything for good is given only once confirmed; a ban for good needs a reason.
 */
function Sanction({p, viewer, powers, onSet}: {p: PlayerData; viewer: number; powers: Powers; onSet: () => void}) {
    const choices = durations(viewer);
    const [length, setLength] = useState("");
    const [custom, setCustom] = useState("");
    const [reason, setReason] = useState("");
    const [shadow, setShadow] = useState(false);
    const [related, setRelated] = useState(false);
    const [done, setDone] = useState<{message: string; affected: string[]; users: string[]} | null>(null);
    const [state, setState] = useState<{busy: Act | null; error: unknown; overwrite: Act | null; confirm: Act | null}>({
        busy: null,
        error: null,
        overwrite: null,
        confirm: null,
    });
    const minutes = forGood(length === CUSTOM ? customMinutes(custom) : length === "" ? null : Number(length));
    const changed = () => {
        setState((s) => ({...s, overwrite: null, confirm: null}));
        setDone(null);
    };
    const run = (act: Act) => {
        if (minutes == null) return;
        const force = state.overwrite === act;
        if (related && state.confirm !== act) {
            // Who it would change, shown before it is confirmed.
            setState((s) => ({...s, busy: act, error: null}));
            setDone(null);
            (act === "ban"
                ? banRelated(p.handle, minutes, reason, null)
                : muteRelated(p.handle, minutes, shadow, reason, force, null)
            ).then(
                (r) => {
                    setDone({message: r.message, affected: r.affected, users: r.users});
                    setState((s) => ({...s, busy: null, confirm: act}));
                },
                (err: unknown) =>
                    setState({
                        busy: null,
                        error: err,
                        overwrite: err instanceof ApiError && err.code === "in_force" ? act : null,
                        confirm: null,
                    }),
            );
            return;
        }
        if (minutes === -1 && state.confirm !== act) {
            setState((s) => ({...s, error: null, confirm: act}));
            return;
        }
        // The users the preview named, which alone the confirmation may change.
        const users = done?.users ?? [];
        setState({busy: act, error: null, overwrite: null, confirm: null});
        setDone(null);
        const call: Promise<unknown> = related
            ? (act === "ban"
                  ? banRelated(p.handle, minutes, reason, users)
                  : muteRelated(p.handle, minutes, shadow, reason, force, users)
              ).then((r) => setDone({message: r.message, affected: r.affected, users: r.users}))
            : act === "ban"
              ? ban(p.handle, minutes, reason)
              : mute(p.handle, minutes, act === "gmute", shadow, reason, force);
        call.then(
            () => {
                setState({busy: null, error: null, overwrite: null, confirm: null});
                setLength("");
                setCustom("");
                setReason("");
                setShadow(false);
                setRelated(false);
                onSet();
            },
            (err: unknown) =>
                setState({
                    busy: null,
                    error: err,
                    overwrite: err instanceof ApiError && err.code === "in_force" ? act : null,
                    confirm: null,
                }),
        );
    };
    const button = (act: Act, label: string, cls: string) => (
        <button
            type="button"
            className={`btn sm ${cls}`}
            disabled={
                state.busy != null || minutes == null || (act === "ban" && minutes === -1 && reason.trim() === "")
            }
            onClick={() => run(act)}
        >
            {state.confirm === act ? "Confirm" : state.overwrite === act ? "Overwrite" : label}
        </button>
    );
    return (
        <div className="st-sanction">
            <label className="field select-field st-rank-field">
                <select
                    aria-label="Length"
                    value={length}
                    onChange={(e) => {
                        setLength(e.target.value);
                        changed();
                    }}
                >
                    <option value="" disabled>
                        Length
                    </option>
                    {choices.map((d) => (
                        <option key={d.minutes} value={d.minutes}>
                            {d.label}
                        </option>
                    ))}
                    {isMod(viewer) && <option value={CUSTOM}>Custom</option>}
                    {related && <option value="0">Lift</option>}
                </select>
                <Icon name="chev" size={14} />
            </label>
            {length === CUSTOM && (
                <label className="field st-minutes">
                    <input
                        aria-label="Minutes"
                        placeholder="Minutes"
                        inputMode="numeric"
                        value={custom}
                        onChange={(e) => {
                            setCustom(e.target.value);
                            changed();
                        }}
                    />
                </label>
            )}
            <label className="field st-reason">
                <input
                    aria-label="Reason"
                    placeholder="Reason"
                    maxLength={128}
                    value={reason}
                    onChange={(e) => {
                        setReason(e.target.value);
                        changed();
                    }}
                />
            </label>
            {powers.mute && (
                <label className="st-check">
                    <input
                        type="checkbox"
                        checked={shadow}
                        onChange={(e) => {
                            setShadow(e.target.checked);
                            changed();
                        }}
                    />
                    Shadow
                </label>
            )}
            {(powers.mute || powers.banRelated) && (
                <Tooltip content="Every user sharing an address with this one">
                    <label className="st-check">
                        <input
                            type="checkbox"
                            checked={related}
                            onChange={(e) => {
                                setRelated(e.target.checked);
                                if (!e.target.checked && length === "0") setLength("");
                                changed();
                            }}
                        />
                        Related
                    </label>
                </Tooltip>
            )}
            {powers.mute && button("mute", "Mute", "")}
            {powers.mute && !related && button("gmute", "Global mute", "")}
            {(related ? powers.banRelated : powers.ban) && button("ban", "Ban", "danger")}
            <Problem error={state.error} />
            {done && (
                <span className="st-done">
                    {done.message}
                    {done.affected.length > 0 && <span className="muted"> {done.affected.join(", ")}</span>}
                </span>
            )}
        </div>
    );
}

/** The user's header: who, rank, sanctions, and the facts staff ask first. */
/** The user's rank as a choice of the groups the viewer may give, set on Save; the rank alone otherwise. */
function Rank({p, viewer, onSet}: {p: PlayerData; viewer: number | null; onSet: () => void}) {
    const groups = viewer == null ? [] : givableGroups(viewer, p.rank);
    const [chosen, setChosen] = useState(p.rank);
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    if (groups.length === 0) return <span className="pill">{p.groupName}</span>;
    return (
        <form
            className="st-rank"
            onSubmit={(e) => {
                e.preventDefault();
                setState({busy: true, error: null});
                setRank(p.handle, chosen).then(
                    () => {
                        setState({busy: false, error: null});
                        onSet();
                    },
                    (err: unknown) => setState({busy: false, error: err}),
                );
            }}
        >
            <label className="field select-field st-rank-field">
                <select aria-label="Rank" value={chosen} onChange={(e) => setChosen(Number(e.target.value))}>
                    {groups.map((g) => (
                        <option key={g.id} value={g.id}>
                            {g.name}
                        </option>
                    ))}
                </select>
                <Icon name="chev" size={14} />
            </label>
            <button type="submit" className="btn sm primary" disabled={state.busy || chosen === p.rank}>
                Set
            </button>
            <Problem error={state.error} />
        </form>
    );
}

function Header({
    p,
    realms,
    now,
    viewer,
    rankViewer,
    powers,
    onSet,
}: {
    p: PlayerData;
    realms: readonly Realm[];
    now: number;
    viewer: number;
    rankViewer: number | null;
    powers: Powers;
    onSet: () => void;
}) {
    return (
        <section className="card st-card st-player">
            <div className="st-who">
                <span className="avatar">{(p.label.slice(0, 1) || "?").toUpperCase()}</span>
                <h1>{p.label}</h1>
                {p.test && <span className="st-test">test</span>}
                <Rank key={p.rank} p={p} viewer={rankViewer} onSet={onSet} />
                <span className="muted num">{p.handle}</span>
                <span className="spacer" />
                {powers.kick && Object.values(p.onlineLimit.online).some((n) => n > 0) && <Kick p={p} onSet={onSet} />}
                {powers.viewAs && <ViewAs p={p} />}
                {powers.remove && p.test && <Delete p={p} />}
            </div>
            <Sanctions p={p} now={now} powers={powers} onSet={onSet} />
            {(powers.ban || powers.mute || powers.banRelated) && (
                <Sanction p={p} viewer={viewer} powers={powers} onSet={onSet} />
            )}
            <div className="st-facts">
                <div>
                    <small>Created</small>
                    <b className="num">{p.createdMs > 0 ? when(p.createdMs) : "—"}</b>
                </div>
                {realms.map((r) => (
                    <div key={r.key}>
                        <small>Online in {r.name}</small>
                        <b className="num">
                            {p.onlineLimit.online[r.key] ?? 0} / {p.onlineLimit.limit}
                        </b>
                    </div>
                ))}
                {p.logins.map((l) => (
                    <div key={`${l.provider}-${l.username}`}>
                        <small>{l.provider === "discord" ? "Discord" : l.provider}</small>
                        <b className="st-login">
                            <PageIcon name={l.provider === "discord" ? "discord" : "key"} />
                            {l.displayName || l.username}
                            {l.subject && <span className="num muted">{l.subject}</span>}
                        </b>
                    </div>
                ))}
            </div>
        </section>
    );
}

/**
 * Each account's character in the realm shown (`realm`, switched by its address): levels, where it is or when last seen,
 * its tile and address where shown, by name until a heading sorts them; null still to come.
 */
function Accounts({
    accounts,
    realms,
    realm,
    href,
    now,
}: {
    accounts: PlayerAccount[] | null;
    realms: readonly Realm[];
    realm: string;
    href: (realm: string) => string;
    now: number;
}) {
    const [sort, setSort] = useState(ACCOUNTS_FIRST);
    const all = (accounts ?? []).map((a) => ({a, c: a.characters.find((c) => c.realm === realm) ?? null}));
    const tiles = all.some((r) => r.c?.x != null);
    const ips = all.some((r) => r.c?.lastIp != null);
    const columns = accountColumns(tiles, ips);
    const rows = sortAccounts(all, columns.some((c) => c.key === sort.by) ? sort : ACCOUNTS_FIRST);
    const cls = "st-chars" + (tiles ? " tiles" : "") + (ips ? " ips" : "");
    return (
        <section className="card st-card">
            <div className="st-titled">
                <h2 className="card-title">Accounts</h2>
                <PhoneSort columns={columns} sort={sort} onSort={setSort} />
                <RealmSwitch realms={realms} shown={realm} href={href} />
            </div>
            <SortHead
                className={`st-thead ${cls}`}
                columns={columns}
                sort={sort}
                rest={0}
                onSort={(c) => setSort((x) => sortClick(x, c.key, c.desc ?? false))}
            />
            {accounts == null && <RowsToCome cls={cls} cols={CHARACTER_COLS} n={2} />}
            {rows.map(({a, c}) => (
                <div key={a.name} className={`st-row ${cls}`} id={`account-${a.name}`}>
                    <span className="grow">
                        {c ? (
                            <a className="st-link" href={characterHref(realm, a.name)} onClick={follow}>
                                {a.name}
                            </a>
                        ) : (
                            <b>{a.name}</b>
                        )}
                        {a.formerNames.length > 0 && (
                            <span className="muted"> was {a.formerNames.map((f) => f.name).join(", ")}</span>
                        )}
                    </span>
                    <span className="num r">{c == null || c.combatLevel === 0 ? "—" : c.combatLevel}</span>
                    <span className="num r">{c ? num(c.totalLevel) : "—"}</span>
                    <span className="num r">{c ? c.questPoints : "—"}</span>
                    <span className="r">
                        {c?.online ? (
                            <span className="online">
                                <span className="dot" />
                                {c.online.world}
                            </span>
                        ) : (
                            <span className="num muted">{c?.lastWorld ?? "—"}</span>
                        )}
                    </span>
                    <span className="num muted r">{c == null ? "—" : c.online ? "now" : ago(c.lastSeenMs, now)}</span>
                    {tiles && <span className="num muted r">{c?.x != null ? `${c.x}, ${c.y}` : "—"}</span>}
                    {ips && <span className="num muted r st-ip">{c?.lastIp ?? "—"}</span>}
                </div>
            ))}
            {accounts != null && rows.length === 0 && <div className="st-empty muted">—</div>}
        </section>
    );
}

function Activity({
    user,
    sort,
    onSort,
}: {
    user: string;
    sort: Sort<ActionSort>;
    onSort: (sort: Sort<ActionSort>) => void;
}) {
    const pages = usePages(
        (cursor) => fetchActivity(user, sort, cursor).then(actionPage),
        `${user}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <>
            {pages.error != null && <Failed error={pages.error} />}
            <ActionRows rows={pages.rows} sort={sort} onSort={onSort} toCome={firstToCome(pages)} />
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

function SessionsHead({
    cls,
    ips,
    sort,
    onSort,
}: {
    cls: string;
    ips: boolean;
    sort: Sort<SessionSort>;
    onSort: (sort: Sort<SessionSort>) => void;
}) {
    return (
        <SortHead
            className={`st-thead ${cls}`}
            columns={sessionColumns(ips)}
            sort={sort}
            rest={0}
            onSort={(c) => onSort(sortClick(sort, c.key, c.desc ?? false))}
        />
    );
}

/** The user's sessions in `sort`'s order; by address for those who see addresses alone. */
function Sessions({
    user,
    ips,
    sort,
    onSort,
}: {
    user: string;
    ips: boolean;
    sort: Sort<SessionSort>;
    onSort: (sort: Sort<SessionSort>) => void;
}) {
    return (
        <SessionList
            load={(cursor) => fetchSessions(user, sort, cursor)}
            pageKey={`${user}\n${sort.by}\n${sort.desc}`}
            ips={ips}
            sort={sort}
            onSort={onSort}
        />
    );
}

/** Game sessions in `sort`'s order, a page at a time; their addresses for those who see addresses. */
export function SessionList({
    load,
    pageKey,
    ips,
    sort,
    onSort,
}: {
    load: (cursor: string | null) => Promise<SessionPage>;
    pageKey: string;
    ips: boolean;
    sort: Sort<SessionSort>;
    onSort: (sort: Sort<SessionSort>) => void;
}) {
    const now = useNow(60_000);
    const pages = usePages((cursor) => load(cursor).then((p) => ({rows: p.sessions, cursor: p.cursor})), pageKey);
    const cls = "st-sess" + (ips ? " ips" : "");
    return (
        <>
            {pages.error != null && <Failed error={pages.error} />}
            <SessionsHead cls={cls} ips={ips} sort={sort} onSort={onSort} />
            {firstToCome(pages) && <RowsToCome cls={cls} cols={SESSION_COLS} />}
            {pages.rows.map((s, i) => (
                // The rows only grow at their end, a page at a time, so a row's place is its key.
                <div key={i} className={`st-row ${cls}`}>
                    <span className="num muted">{when(s.loginAt)}</span>
                    <span className="grow">{s.account ?? s.username}</span>
                    <span className="num r">{s.world}</span>
                    <span className="num muted r">{lasted(s.loginAt, s.logoutAt ?? now)}</span>
                    <span className={s.logoutAt == null ? "good" : "muted"}>
                        {s.logoutAt == null ? "online" : (s.end ?? "—")}
                    </span>
                    <span className="muted grow">
                        {s.client.family ?? "—"} {s.client.version || ""}
                    </span>
                    {ips && <span className="num muted r st-ip">{s.ip ?? "—"}</span>}
                </div>
            ))}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

type Tab = "activity" | "sessions";

/**
 * A player's page: the user's header, its accounts' characters in one realm (`?realm=`, the first while none is), and its
 * activity and sessions, every realm's, as the viewer may read them.
 */
export function Player({
    by,
    realms,
    search,
    capabilities,
    viewerRank,
    viewerUser,
}: {
    by: {account: string} | {user: string};
    realms: readonly Realm[];
    search: string;
    capabilities: readonly string[];
    viewerRank: number;
    viewerUser: string | null;
}) {
    const now = useNow(30_000);
    const key = "account" in by ? `a:${by.account}` : `u:${by.user}`;
    const asked = new URLSearchParams(search).get("realm");
    const realm = realms.find((r) => r.key === asked)?.key ?? realms.at(0)?.key ?? "";
    const player = useOnce(() => fetchPlayer(by), key);
    const tabs: {key: Tab; label: string}[] = [];
    if (capabilities.includes("history")) tabs.push({key: "activity", label: "Activity"});
    if (capabilities.includes("sessions")) tabs.push({key: "sessions", label: "Sessions"});
    const [tabChosen, setTabChosen] = useState<Tab>("activity");
    const [activitySort, setActivitySort] = useState(ACTIONS_FIRST);
    const [sessionSort, setSessionSort] = useState(SESSIONS_FIRST);
    const ips = capabilities.includes("see_private");
    // Bumped by each change made here, so the activity shows its row.
    const [changes, setChanges] = useState(0);
    const tab = tabs.find((t) => t.key === tabChosen)?.key ?? tabs.at(0)?.key ?? null;
    const p = player.data;
    if (player.error != null) {
        return (
            <section className="card st-card">
                <Failed error={player.error} />
            </section>
        );
    }
    const powers = (q: PlayerData): Powers => {
        const may = q.handle !== viewerUser && maySanction(viewerRank, q.rank);
        return {
            ban: may && capabilities.includes("ban"),
            mute: may && capabilities.includes("mute"),
            unban: may && capabilities.includes("ban") && isMod(viewerRank),
            kick: capabilities.includes("kick"),
            banRelated: may && capabilities.includes("ban_related"),
            viewAs: may && capabilities.includes("view_as"),
            remove: capabilities.includes("users"),
        };
    };
    return (
        <>
            {p ? (
                <Header
                    p={p}
                    realms={realms}
                    now={now}
                    viewer={viewerRank}
                    rankViewer={capabilities.includes("manage_ranks") ? viewerRank : null}
                    powers={powers(p)}
                    onSet={() => {
                        player.reload();
                        setChanges((n) => n + 1);
                    }}
                />
            ) : (
                <HeaderToCome sanctions={sanctionsOf(capabilities)} />
            )}
            <Accounts
                accounts={p?.accounts ?? null}
                realms={realms}
                realm={realm}
                href={(r) => playerHref(by, r)}
                now={now}
            />
            {tab && (
                <section className="card st-card">
                    <div className="st-tools">
                        <div className="seg st-tabs" role="tablist">
                            {tabs.map((t) => (
                                <button
                                    key={t.key}
                                    type="button"
                                    role="tab"
                                    aria-selected={t.key === tab}
                                    aria-pressed={t.key === tab}
                                    onClick={() => setTabChosen(t.key)}
                                >
                                    {t.label}
                                </button>
                            ))}
                        </div>
                        {tab === "activity" ? (
                            <PhoneSort columns={ACTION_COLUMNS} sort={activitySort} onSort={setActivitySort} />
                        ) : (
                            <PhoneSort columns={sessionColumns(ips)} sort={sessionSort} onSort={setSessionSort} />
                        )}
                    </div>
                    {!p && tab === "activity" ? (
                        <ActionRows rows={[]} sort={activitySort} onSort={setActivitySort} toCome />
                    ) : !p ? (
                        <>
                            <SessionsHead
                                cls={"st-sess" + (ips ? " ips" : "")}
                                ips={ips}
                                sort={sessionSort}
                                onSort={setSessionSort}
                            />
                            <RowsToCome cls={"st-sess" + (ips ? " ips" : "")} cols={SESSION_COLS} />
                        </>
                    ) : tab === "activity" ? (
                        <Activity key={changes} user={p.handle} sort={activitySort} onSort={setActivitySort} />
                    ) : (
                        <Sessions user={p.handle} ips={ips} sort={sessionSort} onSort={setSessionSort} />
                    )}
                </section>
            )}
        </>
    );
}
