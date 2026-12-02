import {useState} from "react";
import {Icon} from "@world3d/ui/icons";
import {
    ApiError,
    fetchHistory,
    fetchSessions,
    logout,
    logoutEverywhere,
    revokeLauncherSession,
    revokeWebSession,
    setGamePassword,
    type Me,
} from "./api";
import {PageIcon} from "./icons";
import {boot} from "./boot";
import {nameWidth, Sk, skRows} from "./Skeleton";
import {browserName, lasted, sanction, sinceUse} from "./logic";
import {useNow, useOnce} from "./useData";

/** The game password, set or changed: 4 to 20 characters, as registration takes it. */
function GamePassword({me, onChanged}: {me: Me; onChanged: () => void}) {
    const [editing, setEditing] = useState(false);
    const [pw, setPw] = useState("");
    const [state, setState] = useState<{busy: boolean; error: string | null}>({busy: false, error: null});
    const viaPassword = me.session.via === "password";
    const submit = () => {
        setState({busy: true, error: null});
        setGamePassword(pw).then(
            () => {
                setState({busy: false, error: null});
                setEditing(false);
                setPw("");
                onChanged();
            },
            (e: unknown) => setState({busy: false, error: e instanceof ApiError ? e.message : "not set"}),
        );
    };
    return (
        <div className="ac-row">
            <PageIcon name="key" />
            <span className="grow">Game password</span>
            {!editing ? (
                <>
                    <span className={me.user.gamePassword ? "ok" : "muted"}>
                        {me.user.gamePassword ? <Icon name="check" size={14} /> : "—"}
                    </span>
                    <button type="button" className="btn sm" disabled={viaPassword} onClick={() => setEditing(true)}>
                        {me.user.gamePassword ? "Change" : "Set"}
                    </button>
                </>
            ) : (
                <form
                    className="ac-pw"
                    onSubmit={(e) => {
                        e.preventDefault();
                        submit();
                    }}
                >
                    <label className="field">
                        <input
                            type="password"
                            value={pw}
                            minLength={4}
                            maxLength={20}
                            autoComplete="new-password"
                            placeholder="New"
                            onChange={(e) => setPw(e.target.value)}
                        />
                    </label>
                    <button type="submit" className="btn sm primary" disabled={state.busy || pw.length < 4}>
                        Save
                    </button>
                    <button
                        type="button"
                        className="btn sm ghost"
                        aria-label="Cancel"
                        onClick={() => setEditing(false)}
                    >
                        <Icon name="x" size={14} />
                    </button>
                    {state.error && <span className="ac-error">{state.error}</span>}
                </form>
            )}
        </div>
    );
}

/** The Sessions card's rows while they are still to come: this browser's, then one with its Revoke. */
function SessionsToCome() {
    return skRows(2).map((i) => (
        <div key={i} className="ac-hist ac-session" aria-hidden>
            <Sk className="sk-icon" />
            <span className="grow ac-name">
                <Sk w={i === 0 ? 92 : 64} />
            </span>
            <span className="ac-kind">
                <Sk w={56} />
            </span>
            <span className="ac-ip">
                <Sk w={84} />
            </span>
            <span className="ac-used">
                <Sk w={28} />
            </span>
            <span className="ac-revoke">{i > 0 && <Sk w={66} h={28} className="sk-btn" />}</span>
        </div>
    ));
}

/** The History card's rows while they are still to come. */
function HistoryToCome() {
    return skRows(5).map((i) => (
        <div key={i} className="ac-hist" aria-hidden>
            <Sk w={104} />
            <span className="grow">
                <Sk w={nameWidth(i)} />
            </span>
            <Sk w={28} />
            <span className="ac-ip">
                <Sk w={84} />
            </span>
            <span className="ac-ago">
                <Sk w={28} />
            </span>
        </div>
    ));
}

/** A row of the Sessions card: a website session, or a launcher's or runner's. */
interface SessionRow {
    key: string;
    icon: "monitor" | "play" | "bot";
    name: string;
    kind: string;
    ip: string;
    usedMs: number;
    current: boolean;
    revoke: () => Promise<unknown>;
}

/**
 * The user's sessions (docs/launcher.md §4.4): this browser's first, then the rest by their last use; each but this one
 * revocable, which kicks the characters it logged in; and logging out everywhere.
 */
function Sessions({now, ending, setEnding}: {now: number; ending: boolean; setEnding: (on: boolean) => void}) {
    const sessions = useOnce(fetchSessions);
    const [busy, setBusy] = useState<string | null>(null);
    const d = sessions.data;
    const rows: SessionRow[] = d
        ? [
              ...d.sessions.map((s): SessionRow => ({
                  key: "w" + s.id,
                  icon: "monitor",
                  name: s.id === d.current ? "This browser" : "Browser",
                  kind: browserName(s.userAgent),
                  ip: s.peer,
                  usedMs: s.lastSeenMs,
                  current: s.id === d.current,
                  revoke: () => revokeWebSession(s.id),
              })),
              ...d.launchers.map((l): SessionRow => ({
                  key: `l${l.id}`,
                  icon: l.kind === "runner" ? "bot" : "play",
                  name: l.label,
                  kind: l.kind === "runner" ? "Runner" : "Launcher",
                  ip: l.lastIp,
                  usedMs: l.lastUsedMs,
                  current: false,
                  revoke: () => revokeLauncherSession(l.id),
              })),
          ].sort((a, b) => Number(b.current) - Number(a.current) || b.usedMs - a.usedMs)
        : [];
    return (
        <section className="card ac-card" aria-busy={(d == null && sessions.error == null) || undefined}>
            <h2 className="card-title">Sessions</h2>
            {d == null && sessions.error == null && <SessionsToCome />}
            {rows.map((r) => (
                <div key={r.key} className="ac-hist ac-session">
                    <PageIcon name={r.icon} />
                    <span className="grow ac-name">{r.name}</span>
                    <span className="muted ac-kind">{r.kind}</span>
                    <span className="num muted ac-ip">{r.ip}</span>
                    <span className="num muted ac-used">{sinceUse(r.usedMs, now)}</span>
                    <span className="ac-revoke">
                        {!r.current && (
                            <button
                                type="button"
                                className="btn sm"
                                disabled={busy !== null || ending}
                                onClick={() => {
                                    setBusy(r.key);
                                    r.revoke().then(
                                        () => {
                                            setBusy(null);
                                            sessions.reload();
                                        },
                                        () => setBusy(null),
                                    );
                                }}
                            >
                                Revoke
                            </button>
                        )}
                    </span>
                </div>
            ))}
            <div className="ac-foot">
                <button
                    type="button"
                    className="btn danger"
                    disabled={ending}
                    onClick={() => {
                        setEnding(true);
                        logoutEverywhere().then(
                            () => {
                                location.href = "/";
                            },
                            () => setEnding(false),
                        );
                    }}
                >
                    <PageIcon name="logout" />
                    Log out everywhere
                </button>
            </div>
        </section>
    );
}

/** The user's account settings: the game password, the linked logins, their sessions, and the game's login history. */
export function Account({me, onChanged}: {me: Me; onChanged: () => void}) {
    const now = useNow(30_000);
    const history = useOnce(fetchHistory);
    const [ending, setEnding] = useState(false);
    const s = sanction(me.user, now);
    return (
        <main className="ac-page">
            {s && (
                <div className="sanction">
                    <Icon name="alert" />
                    <b>{s.kind}</b>
                    {s.until != null && <span className="num">until {new Date(s.until).toLocaleString()}</span>}
                    {s.reason && <span>{s.reason}</span>}
                </div>
            )}
            <section className="card ac-card">
                <h2 className="card-title">Account</h2>
                {(boot()?.site.gamePasswords ?? true) && <GamePassword me={me} onChanged={onChanged} />}
                {me.user.logins.map((l) => (
                    <div key={l.id} className="ac-row">
                        <PageIcon name={l.provider === "discord" ? "discord" : "key"} />
                        <span className="grow">{l.provider === "discord" ? "Discord" : l.provider}</span>
                        <span className="muted">{l.displayName || l.username}</span>
                        <span className="ok">
                            <Icon name="check" size={14} />
                        </span>
                    </div>
                ))}
                <div className="ac-foot">
                    <button
                        type="button"
                        className="btn"
                        disabled={ending}
                        onClick={() => {
                            setEnding(true);
                            logout().then(
                                () => {
                                    location.href = "/";
                                },
                                () => setEnding(false),
                            );
                        }}
                    >
                        <PageIcon name="logout" />
                        Log out
                    </button>
                </div>
            </section>
            <Sessions now={now} ending={ending} setEnding={setEnding} />
            <section className="card ac-card" aria-busy={(history.data == null && history.error == null) || undefined}>
                <h2 className="card-title">
                    <PageIcon name="clock" /> History
                </h2>
                {history.data == null && history.error == null && <HistoryToCome />}
                {(history.data?.sessions ?? []).map((h) => (
                    <div key={`${h.loginMs}-${h.account}`} className="ac-hist">
                        <span className="num">
                            {new Date(h.loginMs).toLocaleString([], {dateStyle: "short", timeStyle: "short"})}
                        </span>
                        <span className="grow">{h.account}</span>
                        <span className="num muted">W{h.world}</span>
                        <span className="num muted ac-ip">{h.ip}</span>
                        <span className="num muted ac-ago">{lasted(h.loginMs, h.logoutMs > 0 ? h.logoutMs : now)}</span>
                    </div>
                ))}
                {history.data?.sessions.length === 0 && <div className="ac-hist muted">—</div>}
            </section>
        </main>
    );
}
