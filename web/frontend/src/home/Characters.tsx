import {useEffect, useId, useLayoutEffect, useRef, useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import {ApiError, checkName, createAccount, type Me, type Realm} from "./api";
import {CharacterDetail} from "./CharacterDetail";
import {NAME_REASONS, NO_PUBLIC_ADDRESS} from "./content";
import {PageIcon} from "./icons";
import {
    CHARACTERS_EVERY_MS,
    CHARACTERS_FIRST,
    CHARACTER_COLUMNS,
    ago,
    filterRows,
    nextAccount,
    playHref,
    rows,
    sameName,
    sanction,
    sortClick,
    type CharSort,
    type Row,
    type Sort,
} from "./logic";
import {num} from "./numbers";
import {follow, navigate} from "./router";
import {PhoneSort, SortHead} from "./SortHead";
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
 * name enables, and none while the user's next account is still to come (the line says when). `first`, the user's next
 * step: the field lit and focused.
 */
export function NewAccount({me, first = false, onMade}: {me: Me; first?: boolean; onMade: (name: string) => void}) {
    const whyId = useId();
    const inputRef = useRef<HTMLInputElement>(null);
    useEffect(() => {
        if (first) inputRef.current?.focus();
    }, [first]);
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
            className={"ch-new" + (first ? " first" : "")}
            onSubmit={(e) => {
                e.preventDefault();
                submit();
            }}
        >
            <div className="ch-new-row">
                <label className={"field name-field " + (state?.state ?? "")}>
                    <Icon name="user" />
                    <input
                        ref={inputRef}
                        value={name}
                        maxLength={12}
                        placeholder="New account"
                        aria-label="New account"
                        aria-describedby={whyId}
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
            <div className="ch-new-why" id={whyId} aria-live="polite">
                {why}
            </div>
        </form>
    );
}

const MOVE_MS = 320;

/** Moves `el` from `from` to where it now stands, as a transform eased away (it is laid out at its end already). */
function slide(el: HTMLElement, from: DOMRect): void {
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

/**
 * The user's characters in the play page's realm, the page's lower half (`#characters`): one table of every account's
 * character there, searched, filtered by online and sorted by its headings (by name to start; on a phone, by a sort
 * control), each row the whole of it a link; a character's detail beside it (`?c=<account name>` on the play page,
 * `base`), or in its place on a phone. Brought to the front (Play in browser), a row plays its character at once
 * instead, and no detail is shown; a new account there, which plays at once too, comes after the table, or first and lit
 * while the realm has no character of the user's.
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
    onMade,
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
    /** An account made at the front, before its character is played. */
    onMade?: (name: string) => void;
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
    const now = useNow(CHARACTERS_EVERY_MS);
    const [q, setQ] = useState("");
    const [online, setOnline] = useState(false);
    const [sort, setSort] = useState<Sort<CharSort>>(CHARACTERS_FIRST);
    const [fresh, setFresh] = useState<string | null>(made);
    if (made !== fresh && made != null) {
        setQ("");
        setOnline(false);
        setSort(CHARACTERS_FIRST);
        setFresh(made);
    }
    const all = rows(me.user.accounts);
    const here = all.filter((c) => c.realm === realm);
    const list = filterRows(here, q, online, sort);
    const selected = open == null || shown ? null : (here.find((c) => sameName(c.account, open)) ?? null);
    useEffect(() => {
        if (fresh == null) return;
        document.querySelector(".ch-row.fresh")?.scrollIntoView({block: "nearest"});
    });
    const s = sanction(me.user, now);
    const newAccount = shown && (
        <NewAccount
            me={me}
            first={here.length === 0}
            onMade={(name) => {
                onMade?.(name);
                navigate(playHref(world, name));
            }}
        />
    );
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
                {here.length === 0 && newAccount}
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
                            <PhoneSort columns={CHARACTER_COLUMNS} sort={sort} onSort={setSort} />
                        </div>
                        <SortHead
                            className="ch-thead"
                            columns={CHARACTER_COLUMNS}
                            sort={sort}
                            onSort={(c) => setSort((x) => sortClick(x, c.key, c.desc ?? false))}
                        />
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
                                        href={
                                            shown
                                                ? playHref(world, c.account)
                                                : `${base}?c=${encodeURIComponent(c.account)}#characters`
                                        }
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
                                        tabIndex={shown ? -1 : undefined}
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
                {here.length > 0 && newAccount}
            </section>
            {shown && <div className="ch-backdrop" onClick={back} aria-hidden />}
            {front && <div className="ch-held" style={{height: front.height}} aria-hidden />}
        </>
    );
}
