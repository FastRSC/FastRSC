import {useState} from "react";
import {Icon} from "@world3d/ui/icons";
import {useNow, useOnce} from "../home/useData";
import {fetchIps, setIp, type IpHeld} from "./api";
import {Failed, Head, when} from "./common";
import {customMinutes, forGood, ipDurations, isAdmin, until} from "./logic";
import {Problem} from "./Player";

type Kind = "ban" | "mute";

const CUSTOM = "custom";

/**
 * An IP address or an account's name banned or muted (`::ipban`, `::ipmute`): its length (a custom number of minutes
 * too), a reason, then Ban IP or Mute IP; anything for good is given only once confirmed.
 */
function Give({viewer, onSet}: {viewer: number; onSet: () => void}) {
    const [target, setTarget] = useState("");
    const [length, setLength] = useState("");
    const [custom, setCustom] = useState("");
    const [reason, setReason] = useState("");
    const [state, setState] = useState<{busy: boolean; error: unknown; confirm: Kind | null; done: string | null}>({
        busy: false,
        error: null,
        confirm: null,
        done: null,
    });
    const minutes = forGood(length === CUSTOM ? customMinutes(custom) : length === "" ? null : Number(length));
    const changed = () => setState((s) => ({...s, confirm: null}));
    const run = (kind: Kind) => {
        if (minutes == null) return;
        if (minutes === -1 && state.confirm !== kind) {
            setState((s) => ({...s, error: null, confirm: kind}));
            return;
        }
        setState({busy: true, error: null, confirm: null, done: null});
        setIp(kind, target.trim(), minutes, reason).then(
            (r) => {
                setState({busy: false, error: null, confirm: null, done: r.message});
                setTarget("");
                setLength("");
                setCustom("");
                setReason("");
                onSet();
            },
            (err: unknown) => setState({busy: false, error: err, confirm: null, done: null}),
        );
    };
    const button = (kind: Kind, label: string, cls: string) => (
        <button
            type="button"
            className={`btn sm ${cls}`}
            disabled={state.busy || minutes == null || target.trim() === ""}
            onClick={() => run(kind)}
        >
            {state.confirm === kind ? "Confirm" : label}
        </button>
    );
    return (
        <div className="st-sanction">
            <label className="field st-reason">
                <input
                    aria-label="IP or account"
                    placeholder="IP or account"
                    maxLength={64}
                    spellCheck={false}
                    value={target}
                    onChange={(e) => {
                        setTarget(e.target.value);
                        changed();
                    }}
                />
            </label>
            <label className="field st-rank-field">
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
                    {ipDurations(viewer).map((d) => (
                        <option key={d.minutes} value={d.minutes}>
                            {d.label}
                        </option>
                    ))}
                    <option value={CUSTOM}>Custom</option>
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
            {button("mute", "Mute IP", "")}
            {button("ban", "Ban IP", "danger")}
            <Problem error={state.error} />
            {state.done && <span className="st-done">{state.done}</span>}
        </div>
    );
}

/** One kind's hosts held, each with its end and, for Admins, Lift. */
function Held({
    kind,
    title,
    rows,
    now,
    viewer,
    onSet,
}: {
    kind: Kind;
    title: string;
    rows: IpHeld[];
    now: number;
    viewer: number;
    onSet: () => void;
}) {
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    const lift = (host: string) => {
        setState({busy: true, error: null});
        setIp(kind, host, 0, "").then(
            () => {
                setState({busy: false, error: null});
                onSet();
            },
            (err: unknown) => setState({busy: false, error: err}),
        );
    };
    const held = rows.filter((r) => until(r.until, now) != null);
    return (
        <section className="card st-card">
            <h2 className="card-title">{title}</h2>
            <Head className="st-ips">
                <span>IP</span>
                <span>Until</span>
                <span />
            </Head>
            {held.map(({host, until: end}, i) => (
                <div key={host ?? i} className="st-row st-ips">
                    <span className={host == null ? "num grow muted" : "num grow"}>{host ?? "—"}</span>
                    <span className="num muted">{end === -1 ? "for good" : when(end)}</span>
                    <span className="r">
                        {isAdmin(viewer) && host != null && (
                            <button type="button" className="btn sm" disabled={state.busy} onClick={() => lift(host)}>
                                Lift
                            </button>
                        )}
                    </span>
                </div>
            ))}
            {held.length === 0 && <div className="st-empty muted">—</div>}
            <Problem error={state.error} />
        </section>
    );
}

/** The IP bans and IP mutes (`ip_sanctions`): a host given one, and those held, as `::viewipbans` lists them. */
export function Ips({viewerRank}: {viewerRank: number}) {
    const now = useNow(30_000);
    const lists = useOnce(fetchIps, "ips");
    if (lists.error != null) {
        return (
            <section className="card st-card">
                <Failed error={lists.error} />
            </section>
        );
    }
    return (
        <>
            <section className="card st-card">
                <Give viewer={viewerRank} onSet={lists.reload} />
            </section>
            {lists.data && (
                <>
                    <Held
                        kind="ban"
                        title="IP bans"
                        rows={lists.data.bans}
                        now={now}
                        viewer={viewerRank}
                        onSet={lists.reload}
                    />
                    <Held
                        kind="mute"
                        title="IP mutes"
                        rows={lists.data.mutes}
                        now={now}
                        viewer={viewerRank}
                        onSet={lists.reload}
                    />
                </>
            )}
        </>
    );
}
