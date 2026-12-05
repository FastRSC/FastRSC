import {useEffect, useLayoutEffect, useRef, useState} from "react";
import {Icon} from "@world3d/ui/icons";
import {ClearableInput} from "@world3d/ui/ClearableInput";
import {ApiError, checkName, createAccount, type Me, type Realm} from "./api";
import {CharacterDetail} from "./CharacterDetail";
import {NAME_REASONS, NO_PUBLIC_ADDRESS} from "./content";
import {PageIcon} from "./icons";
import {ago, filterRows, nextAccount, playHref, rows, sameName, sanction, type CharSort, type Row} from "./logic";
import {num} from "./numbers";
import {follow, navigate} from "./router";
import {useNow} from "./useData";

interface NameState {
    name: string;
    state: "checking" | "free" | "refused" | "error";
    /** The website's code for why not, while refused. */
    code: string | null;
}

/**
 * A name for a new account, its availability asked as it is typed: a mark at the field's end (a spinner while asked, a
 * check when free, a cross when not), why not on the one line under it, which is always there; Create, which only a free
 * name enables, and none while the user's next account is still to come (the line says when).
 */
export function NewAccount({me, onMade}: {me: Me; onMade: (name: string) => void}) {
    const [name, setName] = useState("");
    const [check, setCheck] = useState<NameState | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    // A refusal's Retry-After, until the user's page is asked again.
    const [refusedUntil, setRefusedUntil] = useState(0);
    const now = useNow(5_000);
    const later = nextAccount(Math.max(me.user.nextCreateMs, refusedUntil), now);
    const typed = name.trim();
    useEffect(() => {
        if (typed === "") return;
        let alive = true;
        const t = setTimeout(() => {
            checkName(typed).then(
                (n) =>
                    alive &&
                    setCheck({name: typed, state: n.available ? "free" : "refused", code: n.available ? null : n.code}),
                () => alive && setCheck({name: typed, state: "error", code: null}),
            );
        }, 250);
        return () => {
            alive = false;
            clearTimeout(t);
        };
    }, [typed]);
    const state: NameState | null =
        typed === "" ? null : check?.name === typed ? check : {name: typed, state: "checking", code: null};
    const full = later != null;
    const why = full
        ? later
        : (error ??
          (state?.state === "refused"
              ? (NAME_REASONS[state.code ?? "other"] ?? NAME_REASONS.other)
              : state?.state === "error"
                ? NAME_REASONS.unchecked
                : ""));
    const submit = () => {
        if (state?.state !== "free" || busy || full) return;
        setBusy(true);
        setError(null);
        createAccount(typed).then(
            (made) => {
                setBusy(false);
                setName("");
                onMade(made.name);
            },
            (e: unknown) => {
                setBusy(false);
                if (e instanceof ApiError && e.status === 429 && e.retryAfterMs != null) {
                    setRefusedUntil(Date.now() + e.retryAfterMs);
                    return;
                }
                setError(
                    e instanceof ApiError && e.status === 409
                        ? NAME_REASONS.taken
                        : e instanceof ApiError && e.code === "address"
                          ? NO_PUBLIC_ADDRESS
                          : NAME_REASONS.other,
                );
            },
        );
    };
    return (
        <form
            className="ch-new"
            onSubmit={(e) => {
                e.preventDefault();
                submit();
            }}
        >
            <div className="ch-new-row">
                <label className={"field name-field " + (state?.state ?? "")}>
                    <Icon name="user" />
                    <input
                        value={name}
                        maxLength={12}
                        placeholder="New account"
                        aria-label="New account"
                        aria-describedby="new-account-why"
                        aria-invalid={state?.state === "refused"}
                        spellCheck={false}
                        autoComplete="off"
                        disabled={full}
                        onChange={(e) => {
                            setName(e.target.value);
                            setError(null);
                        }}
                    />
                    <span className="name-mark" aria-hidden>
                        {state?.state === "checking" && <span className="spin" />}
                        {state?.state === "free" && <Icon name="check" size={14} />}
                        {(state?.state === "refused" || state?.state === "error") && <Icon name="x" size={14} />}
                    </span>
                </label>
                <button type="submit" className="btn primary" disabled={state?.state !== "free" || busy || full}>
                    <Icon name="plus" size={14} />
                    Create
                </button>
            </div>
            <div className="ch-new-why" id="new-account-why" aria-live="polite">
                {why}
            </div>
        </form>
    );
}

const MOVE_MS = 320;

/**
 * Moves `el` from `from` to where it now stands, as a transform eased away (it is laid out at its end already); not
 * under reduced motion.
 */
function slide(el: HTMLElement, from: DOMRect): void {
    if (typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const to = el.getBoundingClientRect();
    if (to.width === 0 || to.height === 0 || typeof el.animate !== "function") return;
    const start = `translate(${from.left - to.left}px, ${from.top - to.top}px) scale(${from.width / to.width}, ${from.height / to.height})`;
    el.animate(
        [
            {transformOrigin: "0 0", transform: start, zIndex: 50},
            {transformOrigin: "0 0", transform: "none", zIndex: 50},
        ],
        {duration: MOVE_MS, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)"},
    );
}

const SORTS: {key: CharSort; label: string}[] = [
    {key: "seen", label: "Last played"},
    {key: "level", label: "Level"},
    {key: "name", label: "Name"},
];

/**
 * The user's characters in the play page's realm, the page's lower half (`#characters`): one table of every account's
 * character there, searched, filtered by online and sorted; a character's detail beside it (`?c=<account name>`
 * on the play page, `base`), or in its place on a phone.
 */
export function Characters({
    me,
    realms,
    base,
    realm,
    open,
    made = null,
    world,
    front = null,
    onBack,
}: {
    me: Me;
    realms: Realm[];
    /** The play page's path, which the characters are part of. */
    base: string;
    /** The realm the play page shows: the table's. */
    realm: string;
    /** The account whose character in the realm is open, its name in any case. */
    open: string | null;
    /** An account just made, highlighted, the table's search, filter and sort reset to show it. */
    made?: string | null;
    /** The world the play page shows, which a row's Play logs its character in to. */
    world: number | null;
    /** Brought to the front, over the page, from where they stood; null in the page. */
    front?: DOMRect | null;
    onBack?: () => void;
}) {
    const sectionRef = useRef<HTMLElement>(null);
    const leavingRef = useRef<DOMRect | null>(null);
    const shown = front != null;
    useLayoutEffect(() => {
        const el = sectionRef.current;
        if (!el) return;
        if (front) {
            slide(el, front);
            el.focus({preventScroll: true});
        } else if (leavingRef.current) {
            slide(el, leavingRef.current);
            leavingRef.current = null;
        }
    }, [front]);
    const back = () => {
        leavingRef.current = sectionRef.current?.getBoundingClientRect() ?? null;
        onBack?.();
    };
    useEffect(() => {
        if (!shown) return;
        const key = (e: KeyboardEvent) => {
            if (e.key === "Escape") back();
        };
        window.addEventListener("keydown", key);
        const html = document.documentElement;
        const was = html.style.overflow;
        html.style.overflow = "hidden";
        return () => {
            window.removeEventListener("keydown", key);
            html.style.overflow = was;
        };
    });
    const now = useNow(30_000);
    const [q, setQ] = useState("");
    const [online, setOnline] = useState(false);
    const [by, setBy] = useState<CharSort>("seen");
    const [fresh, setFresh] = useState<string | null>(made);
    if (made !== fresh && made != null) {
        setQ("");
        setOnline(false);
        setBy("seen");
        setFresh(made);
    }
    const all = rows(me.user.accounts);
    const here = all.filter((c) => c.realm === realm);
    const list = filterRows(here, q, online, by);
    const selected = open == null ? null : (here.find((c) => sameName(c.account, open)) ?? null);
    useEffect(() => {
        if (fresh == null) return;
        document.querySelector(".ch-row.fresh")?.scrollIntoView({block: "nearest"});
    });
    const s = sanction(me.user, now);
    return (
        <>
            <section
                id="characters"
                ref={sectionRef}
                className={"ch-page" + (selected ? " open" : "") + (shown ? " front" : "")}
                role={shown ? "dialog" : undefined}
                aria-modal={shown || undefined}
                aria-label={shown ? "Characters" : undefined}
                tabIndex={shown ? -1 : undefined}
            >
                {shown && (
                    <div className="ch-front-head">
                        <h2 className="num">World {world}</h2>
                        <span className="spacer" />
                        <button type="button" className="btn ghost icon" aria-label="Close" onClick={back}>
                            <Icon name="x" />
                        </button>
                    </div>
                )}
                {s && (
                    <div className="sanction">
                        <Icon name="alert" />
                        <b>{s.kind}</b>
                        {s.until != null && <span className="num">until {new Date(s.until).toLocaleString()}</span>}
                    </div>
                )}
                <div className="ch-split">
                    <section className="card ch-table">
                        <div className="cf">
                            <label className="field cf-find">
                                <Icon name="search" />
                                <ClearableInput value={q} placeholder="Name" onChange={(e) => setQ(e.target.value)} />
                            </label>
                            <button
                                type="button"
                                className={"btn cf-online" + (online ? " on" : "")}
                                aria-pressed={online}
                                onClick={() => setOnline((o) => !o)}
                            >
                                <span className="dot" />
                                Online
                            </button>
                            <label className="field cf-sort">
                                <select
                                    value={by}
                                    aria-label="Sort"
                                    onChange={(e) => setBy(e.target.value as CharSort)}
                                >
                                    {SORTS.map((x) => (
                                        <option key={x.key} value={x.key}>
                                            {x.label}
                                        </option>
                                    ))}
                                </select>
                                <Icon name="chev" />
                            </label>
                        </div>
                        <div className="ch-thead">
                            <span>Name</span>
                            <span className="r">Cb</span>
                            <span className="r">Total</span>
                            <span className="r">Last played</span>
                            <span />
                        </div>
                        <div className="ch-rows">
                            {list.map((c: Row) => (
                                <div
                                    key={c.key}
                                    className={
                                        "ch-row" +
                                        (selected?.key === c.key ? " on" : "") +
                                        (fresh === c.account ? " fresh" : "")
                                    }
                                >
                                    <a
                                        className="ch-open"
                                        href={`${base}?c=${encodeURIComponent(c.account)}#characters`}
                                        onClick={follow}
                                    >
                                        <span className="ch-name">{c.account}</span>
                                        <span className="num r">{c.combatLevel}</span>
                                        <span className="num r">{num(c.totalLevel)}</span>
                                        <span className="r">
                                            {c.online ? (
                                                <span className="online">
                                                    <span className="dot" />
                                                    <span className="num">W{c.online.world}</span>
                                                </span>
                                            ) : (
                                                <span className="muted num">{ago(c.lastSeenMs, now)}</span>
                                            )}
                                        </span>
                                    </a>
                                    <a
                                        className="btn sm icon primary ch-play"
                                        href={playHref(world, c.account)}
                                        onClick={follow}
                                        aria-label={`Play ${c.account}`}
                                    >
                                        <PageIcon name="play" size={14} />
                                    </a>
                                </div>
                            ))}
                            {here.length === 0 && <div className="ch-empty muted">—</div>}
                        </div>
                        <div className="ch-foot num">
                            {list.length} / {here.length}
                        </div>
                    </section>
                    {selected && (
                        <aside className="card ch-panel">
                            <button
                                type="button"
                                className="btn ghost icon ch-close"
                                aria-label="Close"
                                onClick={() => navigate(`${base}#characters`)}
                            >
                                <Icon name="x" />
                            </button>
                            <CharacterDetail
                                row={selected}
                                realm={realms.find((r) => r.key === selected.realm) ?? null}
                                now={now}
                            />
                        </aside>
                    )}
                </div>
            </section>
            {shown && <div className="ch-backdrop" onClick={back} aria-hidden />}
            {front && <div className="ch-held" style={{height: front.height}} aria-hidden />}
        </>
    );
}
