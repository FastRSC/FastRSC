import {type CSSProperties, useEffect, useLayoutEffect, useRef, useState} from "react";
import {NpcIcon} from "@rsc-map-renderer/world3d/NpcIcon.tsx";
import {SkillIcon} from "@rsc-map-renderer/world3d/SkillIcon.tsx";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import {fetchHiscores, type HiscorePage, type HiscoreTable, type Realm} from "./api";
import {useSite} from "./boot";
import {NPC_TABLES} from "./content";
import {RealmSwitch} from "./RealmSwitch";
import {PageIcon} from "./icons";
import {nameWidth, Sk, skRows} from "./Skeleton";
import {
    hiscoreTableOf,
    hiscoreTableParam,
    hiscoreTables,
    IRON_MODES,
    pageLinks,
    repaged,
    type HiscoreChoice,
} from "./logic";
import {num} from "./numbers";
import {follow, navigate} from "./router";
import {useOnce} from "./useData";

/** The page's state, in its address: the table, the mode, the page and the name searched for. */
interface Query {
    table: HiscoreTable;
    mode: number;
    page: number;
    name: string | null;
}

function readQuery(search: string): Query {
    const q = new URLSearchParams(search);
    const table = hiscoreTableOf(q, NPC_TABLES) as HiscoreTable;
    const mode = Number(q.get("mode") ?? 0);
    const page = Number(q.get("page") ?? 1);
    return {
        table,
        mode: Number.isInteger(mode) && mode >= 0 && mode <= 3 ? mode : 0,
        page: Number.isInteger(page) && page >= 1 ? page : 1,
        name: q.get("name"),
    };
}

/** The address of `realm`'s hiscores at `q`, the defaults left out. */
export function hiscoresHref(realm: string, q: Query): string {
    const p = new URLSearchParams();
    const t = hiscoreTableParam(q.table, NPC_TABLES);
    if (t) p.set(t[0], t[1]);
    if (q.mode !== 0) p.set("mode", String(q.mode));
    if (q.page !== 1) p.set("page", String(q.page));
    if (q.name) p.set("name", q.name);
    const s = p.toString();
    return `/hiscores/${encodeURIComponent(realm)}${s ? `?${s}` : ""}`;
}

/** The table of every NPC's kills. */
export const ALL_NPCS: HiscoreChoice = {key: "npcs", label: "All NPCs", skill: null};

/** Every NPC's table, then each NPC's, in the order they are offered. */
export const NPC_CHOICES: HiscoreChoice[] = [
    ALL_NPCS,
    ...NPC_TABLES.map((n) => ({key: `npc:${n.id}`, label: n.name, skill: null})),
];

/** The address of the hiscores page of `realm`'s character of account `name`. */
export const playerHref = (realm: string, name: string) =>
    `/hiscores/${encodeURIComponent(realm)}/${encodeURIComponent(name)}`;

/** A table's icon: its skill's, its NPC's portrait, or a stack for Overall and every NPC. */
export function TableIcon({choice, box}: {choice: HiscoreChoice; box: number}) {
    if (choice.skill) return <SkillIcon skill={choice.skill} box={box} />;
    const npc = /^npc:(\d+)$/.exec(choice.key);
    if (npc) return <NpcIcon id={Number(npc[1])} box={box} />;
    return <Icon name={choice.key === "npcs" ? "npc" : "layers"} size={Math.min(box, 14)} />;
}

const isNpcTable = (t: HiscoreTable) => t === "npcs" || t.startsWith("npc:");

/** The rows a page holds at the fewest (Users.HISCORE_PAGE), which the table keeps room for, and at the most. */
const PER_PAGE = 21;
const PER_PAGE_MAX = 100;

/** How long a resize rests before the rows a page are counted again. */
const FIT_WAIT_MS = 150;

/**
 * The rows a page holds: as many as the table's rows fill off a phone, where the page is one screen high and the rows
 * take what the rest leaves (home.css), at least {@link PER_PAGE}; on a phone, where the page scrolls, {@link PER_PAGE}.
 */
function rowsThatFit(rows: HTMLElement): number {
    if (!matchMedia("(min-width: 720px)").matches) return PER_PAGE;
    const row = parseFloat(getComputedStyle(rows).getPropertyValue("--hs-row"));
    if (!(row > 0)) return PER_PAGE;
    return Math.max(PER_PAGE, Math.min(PER_PAGE_MAX, Math.floor(rows.clientHeight / row)));
}

/** The table's rows while its first page is still to come: a page of them, each column's value a block. */
function RowsToCome({npc, count}: {npc: boolean; count: number}) {
    return skRows(count).map((i) => (
        <div key={i} className="hs-row" aria-hidden>
            <span className="r">
                <Sk w={22} />
            </span>
            <span className="hs-name">
                <Sk w={nameWidth(i)} />
            </span>
            <span className="r">{!npc && <Sk w={20} />}</span>
            <span className="r">
                <Sk w={72} />
            </span>
        </div>
    ));
}

/** How long typing rests before the rows are narrowed to the name. */
const FILTER_WAIT_MS = 250;

/**
 * A realm's hiscores, as rsc.vet offers them: a mode (every character, or an iron man mode the realm has), a table
 * (Overall, Fighting and each skill by experience, or an NPC's kills), a page of rows with page links, and a name
 * that narrows the rows to those holding it as it is typed, each keeping its rank. Each choice is in the address. Off a
 * phone a page holds the rows the table's height fills (21 at the fewest), counted again as the window is resized: the
 * page then the one holding the first row shown, the address moved to it. Each name leads to its character's page.
 */
export function Hiscores({realms, realm, search}: {realms: Realm[]; realm: string | null; search: string}) {
    const key = realm ?? realms.at(0)?.key ?? "";
    const q = readQuery(search);
    const [typed, setTyped] = useState(q.name ?? "");
    const wanted = typed.trim() || null;
    const go = (next: Partial<Query>) => navigate(hiscoresHref(key, {...q, page: 1, name: wanted, ...next}), true);
    // The rows a page holds, counted once laid out, and again as the window is resized: the address then moved to the
    // page holding the first row shown, in the same task, so the rows are asked once.
    const rowsRef = useRef<HTMLDivElement>(null);
    const [per, setPer] = useState<number | null>(null);
    useLayoutEffect(() => {
        const rows = rowsRef.current;
        if (rows == null) return;
        let shown = rowsThatFit(rows);
        setPer(shown);
        let t: ReturnType<typeof setTimeout> | undefined;
        const resized = new ResizeObserver(() => {
            clearTimeout(t);
            t = setTimeout(() => {
                const next = rowsThatFit(rows);
                if (next === shown) return;
                navigate(repaged(location.pathname, location.search, shown, next), true);
                shown = next;
                setPer(next);
            }, FIT_WAIT_MS);
        });
        resized.observe(rows);
        return () => {
            clearTimeout(t);
            resized.disconnect();
        };
    }, []);
    const data = useOnce(
        () => fetchHiscores(key, {...q, per: per ?? PER_PAGE}),
        per == null ? null : `${key}|${search}|${per}`,
    );
    useEffect(() => {
        if (wanted === q.name) return;
        const t = setTimeout(() => go({table: q.table, mode: q.mode, name: wanted}), FILTER_WAIT_MS);
        return () => clearTimeout(t);
    });
    // The rows shown, and the table they are of: the last answer's, kept while the next is asked, so a change of table
    // or page never empties the table first.
    const [shown, setShown] = useState<{table: HiscoreTable; page: HiscorePage} | null>(null);
    if (data.data && shown?.page !== data.data) setShown({table: q.table, page: data.data});
    const page = data.data ?? shown?.page ?? null;
    const coming = page == null && data.error == null;
    const site = useSite();
    // The realm's skills and iron man modes from the site's facts, so the list and the modes are whole from the first paint.
    const facts = site?.realms.find((r) => r.realm === key);
    const skills = hiscoreTables(facts?.skills ?? 18);
    const all = [...skills, ...NPC_CHOICES];
    const chosen = all.find((c) => c.key === q.table) ?? skills[0];
    const npc = isNpcTable(data.data ? q.table : (shown?.table ?? q.table));
    const modes = facts?.modes ?? [];
    const choice = (c: HiscoreChoice) => (
        <button
            type="button"
            key={c.key}
            className={"hs-choice" + (c.key === chosen.key ? " on" : "")}
            aria-pressed={c.key === chosen.key}
            onClick={() => go({table: c.key as HiscoreTable})}
        >
            <span className="hs-ico">
                <TableIcon choice={c} box={18} />
            </span>
            {c.label}
        </button>
    );
    return (
        <main className="hs-page">
            <div className="page-head hs-head">
                <h1>
                    <PageIcon name="trophy" /> Hiscores
                </h1>
                {realms.length > 1 && (
                    <RealmSwitch
                        realms={realms}
                        shown={key}
                        href={(r) => hiscoresHref(r, {...q, page: 1, name: wanted, mode: 0})}
                        className="hs-realms"
                    />
                )}
                <span className="spacer" />
                {modes.length > 0 && (
                    <div className="seg hs-modes" role="radiogroup" aria-label="Mode">
                        {[0, ...modes].map((m) => (
                            <button
                                type="button"
                                key={m}
                                role="radio"
                                aria-checked={q.mode === m}
                                onClick={() => go({mode: m, table: q.table})}
                            >
                                {m === 0 ? "All" : (IRON_MODES[m]?.name ?? String(m))}
                            </button>
                        ))}
                    </div>
                )}
            </div>
            <div className="hs-split">
                <nav className="card hs-tables" aria-label="Table">
                    {skills.map(choice)}
                    <div className="hs-sep">NPCs</div>
                    {NPC_CHOICES.map(choice)}
                </nav>
                <label className="field select-field hs-select">
                    <select
                        value={chosen.key}
                        aria-label="Table"
                        onChange={(e) => go({table: e.target.value as HiscoreTable})}
                    >
                        <optgroup label="Skills">
                            {skills.map((c) => (
                                <option key={c.key} value={c.key}>
                                    {c.label}
                                </option>
                            ))}
                        </optgroup>
                        <optgroup label="NPCs">
                            {NPC_CHOICES.map((c) => (
                                <option key={c.key} value={c.key}>
                                    {c.label}
                                </option>
                            ))}
                        </optgroup>
                    </select>
                    <Icon name="chev" />
                </label>
                <section className="card hs-table">
                    <div className="hs-tools">
                        <h2 className="hs-title">
                            <TableIcon choice={chosen} box={20} />
                            {chosen.label}
                        </h2>
                        <span className="spacer" />
                        <form
                            className="field hs-find"
                            onSubmit={(e) => {
                                e.preventDefault();
                                go({table: q.table, mode: q.mode, name: wanted});
                            }}
                        >
                            <Icon name="search" />
                            <ClearableInput
                                value={typed}
                                placeholder="Name"
                                maxLength={12}
                                spellCheck={false}
                                onChange={(e) => setTyped(e.target.value)}
                            />
                        </form>
                    </div>
                    <div className="hs-thead">
                        <span className="r">Rank</span>
                        <span>Name</span>
                        <span className="r">{npc ? "" : "Level"}</span>
                        <span className="r">{npc ? "Kills" : "XP"}</span>
                    </div>
                    <div className="hs-rows" ref={rowsRef} aria-busy={coming || undefined}>
                        {coming && <RowsToCome npc={npc} count={per ?? PER_PAGE} />}
                        {page?.rows.map((r) => (
                            <div key={r.rank} className={"hs-row" + (page.found === r.rank ? " found" : "")}>
                                <span className="num r muted">{num(r.rank)}</span>
                                <a className="hs-name" href={playerHref(key, r.account)} onClick={follow}>
                                    {r.account}
                                    {r.iron > 0 && <span className="hs-iron">{IRON_MODES[r.iron]?.tag ?? ""}</span>}
                                </a>
                                <span className="num r">{npc ? "" : num(r.level)}</span>
                                <span className="num r">{num(r.value)}</span>
                            </div>
                        ))}
                        {page?.rows.length === 0 && <div className="hs-empty muted">—</div>}
                    </div>
                    <nav
                        className="hs-pager"
                        aria-label="Pages"
                        // Every slot as wide as the last page's number, so no link moves from page to page.
                        style={page ? ({"--hs-digits": String(page.pages).length} as CSSProperties) : undefined}
                    >
                        {coming && skRows(7).map((i) => <Sk key={i} w={36} h={28} className="sk-btn" />)}
                        {page && page.pages > 1 && (
                            <>
                                <PageStep
                                    to={page.page > 1 ? hiscoresHref(key, {...q, page: page.page - 1}) : null}
                                    label="Previous page"
                                    icon="back"
                                />
                                {pageLinks(page.page, page.pages).map((p, i) =>
                                    p == null ? (
                                        <span key={`gap${i}`} className="hs-gap muted">
                                            …
                                        </span>
                                    ) : (
                                        <a
                                            key={`slot${i}`}
                                            href={hiscoresHref(key, {...q, page: p})}
                                            onClick={follow}
                                            className={"btn sm num" + (p === page.page ? " on" : "")}
                                            aria-current={p === page.page ? "page" : undefined}
                                        >
                                            {p}
                                        </a>
                                    ),
                                )}
                                <PageStep
                                    to={page.page < page.pages ? hiscoresHref(key, {...q, page: page.page + 1}) : null}
                                    label="Next page"
                                    icon="next"
                                />
                            </>
                        )}
                    </nav>
                </section>
            </div>
        </main>
    );
}

/** The pager's step to the page before or after: in its place, off, on the first or the last page. */
function PageStep({to, label, icon}: {to: string | null; label: string; icon: "back" | "next"}) {
    const glyph = <Icon name="back" />;
    const cls = "btn sm hs-step" + (icon === "next" ? " next" : "");
    return to ? (
        <a href={to} onClick={follow} className={cls} aria-label={label}>
            {glyph}
        </a>
    ) : (
        <span className={cls + " off"} aria-hidden>
            {glyph}
        </span>
    );
}
