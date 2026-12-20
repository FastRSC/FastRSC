import {lazy, Suspense, useEffect, useMemo, useRef, useState} from "react";
import {EquipmentDoll} from "@rsc-map-renderer/livemap/EquipmentDoll.tsx";
import {InventoryGrid, type ItemFacts} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {fetchNpcDefs, setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {drafted, type Shown} from "../character/draft";
import {anyPower, EditBar} from "../character/Edits";
import {FatigueFact, stageTile, type Tile, TileFact} from "../character/InPlace";
import {draftRules, type Editing, Fact, fatiguePercent, Panels} from "../character/Panels";
import {ALL_TRAITS} from "../character/traits";
import {ProgressCard} from "../character/Progress";
import type {Realm} from "../home/api";
import {useItemFacts, wornItems} from "../itemFacts";
import {PageIcon} from "../home/icons";
import {ago, sortClick, type Sort} from "../home/logic";
import {num} from "../home/numbers";
import {RealmMap} from "../home/RealmMap";
import {follow, useHoldPage} from "../home/router";
import {SkFill} from "../home/Skeleton";
import {PhoneSort, SortHead} from "../home/SortHead";
import {useNow, useOnce} from "../home/useData";
import {
    fetchActions,
    fetchCharacterLog,
    fetchCharacterPage,
    fetchCharacterSessions,
    fetchCharacterStaff,
    fetchHandovers,
    type CharacterLive,
    type CharacterLogLine,
    type CharacterPage,
    type CharacterState,
    type Handover,
    type StaffEdit,
} from "./api";
import {ActionRows, actionPage, Failed, firstToCome, Head, More, usePages, when} from "./common";
import {editPowers, useEditor} from "./Edits";
import {followOnSite} from "../live/mapLink";
import {
    ACTION_COLUMNS,
    ACTIONS_FIRST,
    characterHref,
    followAddress,
    followCamera,
    HANDOVER_COLUMNS,
    HANDOVERS_FIRST,
    KILL_COLUMNS,
    KILLS_FIRST,
    playerHref,
    sessionColumns,
    SESSIONS_FIRST,
    sortKills,
    type ActionSort,
    type HandoverSort,
    type SessionSort,
} from "./logic";
import {Problem, SessionList} from "./Player";
import {ACTION_COLS, RowsToCome} from "./toCome";

const IRON = ["—", "Ironman", "Ultimate", "Hardcore"];

/** The players' group: a lesser number is staff's. */
const USER = 10;

/** The world map, a chunk of its own: loaded as the page first shows a character's world. */
const EmbeddedMap = lazy(() => import("../world/Embedded"));

/**
 * What the character's world shows of it now, while the viewer reads characters: null while no world of the realm
 * shows it, and again once it no longer does; a login, a logout and a hop show here as they happen.
 */
function useLive(realm: string, name: string, on: boolean): CharacterLive | null {
    const key = on ? `${realm}\n${name}` : null;
    const [state, setState] = useState<{key: string | null; live: CharacterLive | null}>({key, live: null});
    useEffect(() => {
        if (key == null) return;
        return followOnSite(realm, name, (s) =>
            setState({key, live: s.kind === "shown" ? (s.records as unknown as CharacterLive) : null}),
        );
    }, [key, realm, name]);
    return state.key === key ? state.live : null;
}

const NO_NAMES: ReadonlyMap<number, string> = new Map();

/** The NPCs' names by id, the realm's. */
function useNpcNames(root: string | null): ReadonlyMap<number, string> {
    const [names, setNames] = useState(NO_NAMES);
    useEffect(() => {
        if (root == null) return;
        let alive = true;
        fetchNpcDefs().then(
            (defs) => alive && setNames(new Map(defs.map((d) => [d.id, d.name ?? `NPC ${d.id}`]))),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [root]);
    return names;
}

/**
 * What the page shows of the character that its edits change: as last saved, or as its world shows it while online.
 */
function shownOf(s: CharacterState, live: CharacterLive | null): Shown {
    return {
        x: live?.x ?? s.x,
        y: live ? live.y + live.floor * 944 : s.y,
        fatigue: live?.fatigue ?? s.fatigue,
        inventory: (live?.inventory ?? s.inventory).map((h) => ({
            item: h.item,
            amount: h.amount,
            noted: h.noted === true,
            worn: h.worn === true,
        })),
        bank: (live?.bank ?? s.bank).map((h) => ({item: h.item, amount: h.amount, noted: false, worn: false})),
        equipment: live?.equipment ?? s.equipment,
        skills: live?.skills ?? s.skills,
        quests: live?.quests ?? s.quests,
        cache: live?.cache ?? s.cache,
    };
}

/**
 * What else the save holds: quests and their stages, the cache, the kills by NPC, the bank presets; the quests and cache
 * as its world shows them while online.
 */
function Saved({
    p,
    view,
    facts,
    npcs,
    edit,
}: {
    p: CharacterPage;
    view: Shown | null;
    facts: ItemFacts | undefined;
    npcs: ReadonlyMap<number, string>;
    edit: Editing | null;
}) {
    const s = p.state;
    const [killSort, setKillSort] = useState(KILLS_FIRST);
    if (!s) return null;
    const npcName = (npc: number) => npcs.get(npc) ?? `NPC ${npc}`;
    const itemName = (id: number) => facts?.[String(id)]?.name ?? "Item";
    return (
        <ProgressCard
            questList={p.questList ?? []}
            stages={view?.quests ?? s.quests}
            cache={view?.cache ?? s.cache}
            questEditor={edit?.powers.quests ? edit.editor : null}
            cacheEditor={edit?.powers.cache ? edit.editor : null}
            more={[
                {
                    key: "kills",
                    label: "Kills",
                    tools: <PhoneSort columns={KILL_COLUMNS} sort={killSort} onSort={setKillSort} />,
                    body: (
                        <>
                            <SortHead
                                className="st-thead st-kills"
                                columns={KILL_COLUMNS}
                                sort={killSort}
                                rest={0}
                                onSort={(c) => setKillSort(sortClick(killSort, c.key, c.desc ?? false))}
                            />
                            {sortKills(s.kills, killSort, npcName).map((k) => (
                                <div key={k.npc} className="st-row st-kills">
                                    <span>{npcName(k.npc)}</span>
                                    <span className="num r">{num(k.count)}</span>
                                </div>
                            ))}
                            {s.kills.length === 0 && <div className="st-empty muted">—</div>}
                        </>
                    ),
                },
                {
                    key: "presets",
                    label: "Presets",
                    body: (
                        <div className="st-presets">
                            {s.presets.map((pr) => (
                                <div key={pr.preset} className="st-preset">
                                    <h3 className="section-label">Preset {pr.preset + 1}</h3>
                                    <InventoryGrid
                                        items={pr.inventory.map((h) => ({
                                            id: h.item,
                                            amount: h.amount,
                                            worn: false,
                                            noted: h.noted === true,
                                        }))}
                                        defs={facts}
                                        name={itemName}
                                    />
                                    <EquipmentDoll
                                        worn={wornItems(
                                            pr.equipment.map((e) => ({id: e.item, amount: e.amount})),
                                            facts,
                                        )}
                                        defs={facts}
                                    />
                                </div>
                            ))}
                            {s.presets.length === 0 && <div className="st-empty muted">—</div>}
                        </div>
                    ),
                },
            ]}
        />
    );
}

/** A log line's items, by name, with their amounts. */
function itemsText(items: {item: number; amount: number}[] | null, facts: ItemFacts | undefined): string {
    if (!items || items.length === 0) return "—";
    return items
        .map((i) => `${facts?.[String(i.item)]?.name ?? "Item"}${i.amount > 1 ? ` × ${num(i.amount)}` : ""}`)
        .join(", ");
}

/** A log line's text: its message, a trade's items each way, else its detail. */
function lineText(l: CharacterLogLine, facts: ItemFacts | undefined): string {
    if (l.kind === "trade") return `${itemsText(l.actorItems, facts)} ⇄ ${itemsText(l.targetItems, facts)}`;
    if (l.message) return l.message;
    if (!l.detail) return "";
    return Object.entries(l.detail)
        .map(([k, v]) => `${k} ${typeof v === "string" ? v : JSON.stringify(v)}`)
        .join(" · ");
}

interface Kinds {
    key: string;
    label: string;
    kinds: string;
    needs: string;
}

const ALL_KINDS: Kinds = {key: "all", label: "All", kinds: "", needs: "logs_chat"};

const KINDS: Kinds[] = [
    ALL_KINDS,
    {key: "chat", label: "Chat", kinds: "chat,global,private", needs: "logs_chat"},
    {key: "trade", label: "Trades", kinds: "trade", needs: "logs_play"},
    {key: "generic", label: "Events", kinds: "generic", needs: "logs_play"},
    {key: "drop", label: "Drops", kinds: "drop", needs: "logs_play"},
];

function GameLog({
    realm,
    name,
    facts,
    capabilities,
}: {
    realm: string;
    name: string;
    facts: ItemFacts | undefined;
    capabilities: readonly string[];
}) {
    const kinds = KINDS.filter((k) => capabilities.includes(k.needs));
    const [chosen, setChosen] = useState("all");
    const kind = kinds.find((k) => k.key === chosen) ?? ALL_KINDS;
    const pages = usePages(
        (cursor) => fetchCharacterLog(realm, name, kind.kinds, cursor).then((p) => ({rows: p.lines, cursor: p.cursor})),
        `${realm}/${name}/${kind.key}`,
    );
    return (
        <>
            <div className="st-tools st-subtools">
                <div className="seg" role="radiogroup" aria-label="Kinds">
                    {kinds.map((k) => (
                        <button
                            key={k.key}
                            type="button"
                            role="radio"
                            aria-checked={k.key === kind.key}
                            aria-pressed={k.key === kind.key}
                            onClick={() => setChosen(k.key)}
                        >
                            {k.label}
                        </button>
                    ))}
                </div>
            </div>
            {pages.error != null && <Failed error={pages.error} />}
            <Head className="st-log">
                <span>When</span>
                <span>Kind</span>
                <span>With</span>
                <span className="r">World</span>
                <span>What</span>
            </Head>
            {firstToCome(pages) && <RowsToCome cls="st-log" cols={ACTION_COLS.slice(0, 5)} />}
            {pages.rows.map((l, i) => {
                const other = l.actor?.toLowerCase() === name.toLowerCase() ? l.target : l.actor;
                return (
                    <div key={i} className="st-row st-log">
                        <span className="num muted">{when(l.atMs)}</span>
                        <span className="muted">{l.kind}</span>
                        <span className="grow">
                            {other ? (
                                <a className="st-link" href={characterHref(realm, other)} onClick={follow}>
                                    {other}
                                </a>
                            ) : (
                                "—"
                            )}
                        </span>
                        <span className="num muted r">{l.world}</span>
                        <span className="st-act-detail">{lineText(l, facts)}</span>
                    </div>
                );
            })}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

function Handovers({
    realm,
    name,
    facts,
    sort,
    onSort,
}: {
    realm: string;
    name: string;
    facts: ItemFacts | undefined;
    sort: Sort<HandoverSort>;
    onSort: (sort: Sort<HandoverSort>) => void;
}) {
    const pages = usePages(
        (cursor) => fetchHandovers(realm, name, sort, cursor).then((p) => ({rows: p.handovers, cursor: p.cursor})),
        `${realm}/${name}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <>
            {pages.error != null && <Failed error={pages.error} />}
            <SortHead
                className="st-thead st-hand"
                columns={HANDOVER_COLUMNS}
                sort={sort}
                rest={0}
                onSort={(c) => onSort(sortClick(sort, c.key, c.desc ?? false))}
            />
            {firstToCome(pages) && <RowsToCome cls="st-hand" cols={ACTION_COLS.slice(0, 6)} />}
            {pages.rows.map((h: Handover, i) => (
                <div key={i} className="st-row st-hand">
                    <span className="num muted">{when(h.atMs)}</span>
                    <span className={h.gave ? "st-gave" : "good"}>{h.gave ? "gave" : "took"}</span>
                    <span className="grow">
                        {h.other ? (
                            <a className="st-link" href={characterHref(realm, h.other)} onClick={follow}>
                                {h.other}
                            </a>
                        ) : (
                            "—"
                        )}
                    </span>
                    <span>
                        {facts?.[String(h.item)]?.name ?? "Item"}
                        {h.noted && <span className="muted"> (noted)</span>}
                    </span>
                    <span className="num r">{num(h.amount)}</span>
                    <span className="muted">{h.cause}</span>
                    <span className="num muted r">{h.world}</span>
                </div>
            ))}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

/** The staff rows about the character's account: its sanctions and changes. */
function StaffRows({
    realm,
    name,
    sort,
    onSort,
}: {
    realm: string;
    name: string;
    sort: Sort<ActionSort>;
    onSort: (sort: Sort<ActionSort>) => void;
}) {
    const pages = usePages(
        (cursor) => fetchCharacterStaff(realm, name, sort, cursor).then(actionPage),
        `${realm}/${name}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <>
            {pages.error != null && <Failed error={pages.error} />}
            <ActionRows rows={pages.rows} sort={sort} onSort={onSort} toCome={firstToCome(pages)} />
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

/** The staff rows the character's account gave, for a staff member's character. */
function GivenRows({
    name,
    sort,
    onSort,
}: {
    name: string;
    sort: Sort<ActionSort>;
    onSort: (sort: Sort<ActionSort>) => void;
}) {
    const pages = usePages(
        (cursor) =>
            fetchActions({
                issuer: name,
                account: "",
                actions: [],
                routine: true,
                fromMs: null,
                toMs: null,
                sort,
                cursor,
            }).then(actionPage),
        `${name}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <>
            {pages.error != null && <Failed error={pages.error} />}
            <ActionRows rows={pages.rows} sort={sort} onSort={onSort} toCome={firstToCome(pages)} />
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </>
    );
}

type LogTab = "log" | "handovers" | "staff" | "given" | "sessions";

/** The character's logs, newest first until a heading sorts them (the game log by time alone), as the viewer may read them. */
function Logs({
    realm,
    name,
    staff,
    facts,
    capabilities,
}: {
    realm: string;
    name: string;
    staff: boolean;
    facts: ItemFacts | undefined;
    capabilities: readonly string[];
}) {
    const tabs: {key: LogTab; label: string}[] = [];
    if (capabilities.includes("logs_chat")) tabs.push({key: "log", label: "Game log"});
    if (capabilities.includes("logs_play")) tabs.push({key: "handovers", label: "Hand-overs"});
    if (capabilities.includes("history")) tabs.push({key: "staff", label: "Staff"});
    if (staff && capabilities.includes("audit_all")) tabs.push({key: "given", label: "As staff"});
    if (capabilities.includes("sessions")) tabs.push({key: "sessions", label: "Sessions"});
    const [chosen, setChosen] = useState<LogTab>("log");
    const [handSort, setHandSort] = useState(HANDOVERS_FIRST);
    const [staffSort, setStaffSort] = useState(ACTIONS_FIRST);
    const [givenSort, setGivenSort] = useState(ACTIONS_FIRST);
    const [sessionSort, setSessionSort] = useState<Sort<SessionSort>>(SESSIONS_FIRST);
    const ips = capabilities.includes("see_private");
    const tab = tabs.find((t) => t.key === chosen)?.key ?? tabs.at(0)?.key ?? null;
    if (!tab) return null;
    return (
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
                            onClick={() => setChosen(t.key)}
                        >
                            {t.label}
                        </button>
                    ))}
                </div>
                {tab === "handovers" && <PhoneSort columns={HANDOVER_COLUMNS} sort={handSort} onSort={setHandSort} />}
                {tab === "staff" && <PhoneSort columns={ACTION_COLUMNS} sort={staffSort} onSort={setStaffSort} />}
                {tab === "given" && <PhoneSort columns={ACTION_COLUMNS} sort={givenSort} onSort={setGivenSort} />}
                {tab === "sessions" && (
                    <PhoneSort columns={sessionColumns(ips)} sort={sessionSort} onSort={setSessionSort} />
                )}
            </div>
            {tab === "log" && <GameLog realm={realm} name={name} facts={facts} capabilities={capabilities} />}
            {tab === "handovers" && (
                <Handovers realm={realm} name={name} facts={facts} sort={handSort} onSort={setHandSort} />
            )}
            {tab === "staff" && <StaffRows realm={realm} name={name} sort={staffSort} onSort={setStaffSort} />}
            {tab === "given" && <GivenRows name={name} sort={givenSort} onSort={setGivenSort} />}
            {tab === "sessions" && (
                <SessionList
                    load={(cursor) => fetchCharacterSessions(realm, name, sessionSort, cursor)}
                    pageKey={`${realm}/${name}\n${sessionSort.by}\n${sessionSort.desc}`}
                    ips={ips}
                    sort={sessionSort}
                    onSort={setSessionSort}
                />
            )}
        </section>
    );
}

/**
 * The character's world map, following it, or its ghost where it was last saved while it is offline. The map keeps the
 * address it opened at while the page shows the character on that world: it follows the character itself, a logout to
 * its ghost and a login back. With `onTeleport`, a ground tile's menu in the map offers "Teleport player", which hands
 * the tile to it.
 */
function Followed({
    realms,
    realm,
    world,
    account,
    at,
    offline,
    look = null,
    onTeleport,
}: {
    realms: readonly Realm[];
    realm: Realm;
    world: number;
    account: string;
    at: {x: number; z: number} | null;
    offline: boolean;
    /** The look its ghost is drawn with, its save's, while offline. */
    look?: string | null;
    onTeleport: ((to: Tile) => void) | null;
}) {
    const [address] = useState(() => followAddress(world, account, at, offline, look));
    const [camera] = useState(() => followCamera(at));
    // The map is made once from its address; the ghost it draws follows the page's tile and look after (an edit).
    const ghost = offline && at ? {x: at.x, z: at.z, look} : null;
    return (
        <section className="card st-map">
            <Suspense fallback={null}>
                <EmbeddedMap
                    realms={realms}
                    realm={realm}
                    address={address}
                    camera={camera}
                    onTeleport={onTeleport}
                    ghost={ghost}
                />
            </Suspense>
            <a className="btn surface cd-open" href={`/map?${address.toString()}`} target="_blank" rel="noopener">
                <PageIcon name="map" />
                Pop out
            </a>
        </section>
    );
}

/**
 * Where the character is: its world's map following it while online, else on its ghost, as its save looks, where it was
 * last saved, in the world it was last on (the realm's first when that is not one of the realm's); the realm's map where
 * no world is known.
 */
function Where({
    p,
    at,
    realms,
    realm,
    live,
    onTeleport,
}: {
    p: CharacterPage;
    /** Where the page shows it: its tile, `z` absolute, as saved, as its world shows it, or as the draft leaves it. */
    at: {x: number; z: number} | null;
    realms: readonly Realm[];
    realm: Realm | null;
    live: CharacterLive | null;
    onTeleport: ((to: Tile) => void) | null;
}) {
    const id = p.identity;
    const s = p.state;
    // Online now, or when the page loaded: a hop to another world opens that world's map.
    const onWorld = live?.world ?? id.online?.world ?? null;
    if (onWorld != null) {
        const of = realms.find((r) => r.worlds.includes(onWorld)) ?? realm;
        return of ? (
            <Followed
                key={`${onWorld}\n${id.account}`}
                realms={realms}
                realm={of}
                world={onWorld}
                account={id.account}
                at={at}
                offline={false}
                onTeleport={onTeleport}
            />
        ) : null;
    }
    if (!s || !realm) return null;
    const world = id.lastWorld != null && realm.worlds.includes(id.lastWorld) ? id.lastWorld : realm.worlds.at(0);
    if (world != null) {
        return (
            <Followed
                key={`${world}\n${id.account}`}
                realms={realms}
                realm={realm}
                world={world}
                account={id.account}
                at={at}
                offline
                look={p.look}
                onTeleport={onTeleport}
            />
        );
    }
    return (
        <section className="card st-map">
            <RealmMap
                root={realm.root}
                center={{x: 0.5, y: 0.5}}
                scale={0.7}
                focus={{x: s.x, z: s.y}}
                pins={[
                    {
                        x: s.x,
                        z: s.y,
                        node: (
                            <span className="me-pin">
                                <i />
                                <b>{id.account}</b>
                            </span>
                        ),
                    },
                ]}
            />
        </section>
    );
}

/**
 * A character's staff page (docs/staff-pages.md): who it is, where, the game's panels of it and what else its save
 * holds, then its logs, each as the viewer's capabilities allow. What it holds and where it stands follow its world
 * while it is online.
 */
export function Character({
    realm,
    name,
    realms,
    capabilities,
}: {
    realm: string;
    name: string;
    realms: readonly Realm[];
    capabilities: readonly string[];
}) {
    const now = useNow(30_000);
    const page = useOnce(() => fetchCharacterPage(realm, name), `${realm}/${name}`);
    const realmRow = realms.find((r) => r.key === realm) ?? null;
    const root = realmRow?.root ?? null;
    const traits = realmRow?.client ?? ALL_TRAITS;
    useEffect(() => {
        if (root != null) setAssetRoot(root, true);
    }, [root]);
    const facts = useItemFacts(root);
    const npcs = useNpcNames(root);
    const p = page.data;
    const live = useLive(realm, name, capabilities.includes("character"));
    const powers = useMemo(() => editPowers(capabilities), [capabilities]);
    const [editing, setEditing] = useState(false);
    const state = page.data?.state ?? null;
    const shown = useMemo(() => (state ? shownOf(state, live) : null), [state, live]);
    // A save's edits, shown on what the page showed when they were made until the page shows the character anew: the
    // values never go back to what they were while the reload is on its way.
    const shownRef = useRef(shown);
    useEffect(() => {
        shownRef.current = shown;
    });
    const [made, setMade] = useState<{on: Shown | null; edits: readonly StaffEdit[]} | null>(null);
    const editor = useEditor(realm, name, (edits) => {
        setMade({on: shownRef.current, edits});
        page.reload();
    });
    const unsaved = editor.drafts.length > 0;
    useHoldPage(unsaved ? "Discard the unsaved changes?" : null);
    const tab = page.data?.equipmentTab ?? (shown != null && shown.equipment.length > 0);
    const rules = useMemo(() => draftRules(facts, tab), [facts, tab]);
    const view = useMemo(
        () =>
            shown
                ? drafted(
                      shown,
                      [...(made?.on === shown ? made.edits : []), ...editor.drafts.map((d) => d.edit)],
                      rules,
                  )
                : null,
        [shown, made, editor.drafts, rules],
    );
    if (page.error != null) {
        return (
            <section className="card st-card">
                <Failed error={page.error} />
            </section>
        );
    }
    if (!p) {
        return (
            <section className="card st-player st-coming">
                <SkFill />
            </section>
        );
    }
    const id = p.identity;
    const s = p.state;
    const tile = view ? {x: view.x, y: view.y % 944, floor: Math.floor(view.y / 944)} : live;
    const edit: Editing | null = editing && s ? {powers, editor, online: id.online != null} : null;
    // The map's "Teleport player": the Tile fact's edit, staged as if the tile were typed there.
    const teleport =
        powers.location && tile
            ? (to: Tile) => {
                  setEditing(true);
                  stageTile(editor, tile, to);
              }
            : null;
    return (
        <>
            <section className="card st-player">
                <div className="st-who">
                    <h1>{id.account}</h1>
                    <span className={`realm-tag ${id.realm}`}>{realmRow?.name ?? id.realm}</span>
                    <span className="pill">{id.groupName}</span>
                    {id.online ? (
                        <span className="online">
                            <span className="dot" />
                            {id.online.worldName}
                        </span>
                    ) : (
                        <span className="muted">offline</span>
                    )}
                    <span className="spacer" />
                    {s && anyPower(powers) && (
                        <button
                            type="button"
                            className={"btn sm" + (editing ? " primary" : "")}
                            aria-pressed={editing}
                            onClick={() => {
                                if (editing && unsaved && !confirm("Discard the unsaved changes?")) return;
                                if (editing) editor.discard();
                                setEditing(!editing);
                            }}
                        >
                            Edit
                        </button>
                    )}
                    <a className="btn sm" href={playerHref({account: id.account}, id.realm)} onClick={follow}>
                        Player
                    </a>
                </div>
                <div className="st-facts">
                    <Fact label="User">
                        {id.user ? (
                            <a className="st-link" href={`/staff/u/${id.user}`} onClick={follow}>
                                {id.label ?? id.user}
                            </a>
                        ) : (
                            "—"
                        )}
                    </Fact>
                    <Fact label="Iron man">
                        {id.ironMode == null ? "—" : (IRON[id.ironMode] ?? id.ironMode)}
                        {id.ironHcDeath != null && id.ironHcDeath > 0 && " (died)"}
                    </Fact>
                    <Fact label="Combat">
                        <span className="num">{live?.combat ?? id.combatLevel}</span>
                    </Fact>
                    <Fact label="Total">
                        <span className="num">{num(id.totalLevel)}</span>
                    </Fact>
                    {live && (
                        <Fact label="Hits">
                            <span className="num">
                                {live.hp}/{live.maxHp}
                            </span>
                            <span className="st-gave" style={{visibility: live.inCombat ? "visible" : "hidden"}}>
                                fighting
                            </span>
                        </Fact>
                    )}
                    {tile && (
                        <Fact label={live ? "Tile" : "Saved tile"}>
                            <TileFact
                                x={tile.x}
                                y={tile.y}
                                floor={tile.floor}
                                editor={edit?.powers.location ? editor : null}
                            />
                        </Fact>
                    )}
                    {s && traits.fatigue && (
                        <Fact label="Fatigue">
                            <FatigueFact
                                fatigue={view?.fatigue ?? s.fatigue}
                                percent={fatiguePercent(view?.fatigue ?? s.fatigue)}
                                editor={edit?.powers.fatigue ? editor : null}
                            />
                        </Fact>
                    )}
                    {s && (
                        <Fact label="PK kills">
                            <span className="num">{num(s.pkKills)}</span>
                        </Fact>
                    )}
                    {s && (
                        <Fact label="PK deaths">
                            <span className="num">{num(s.pkDeaths)}</span>
                        </Fact>
                    )}
                    {s && (
                        <Fact label="NPC kills">
                            <span className="num">{num(s.npcKills)}</span>
                        </Fact>
                    )}
                    <Fact label="Created">
                        <span className="num">{when(id.createdMs)}</span>
                    </Fact>
                    <Fact label="Last login">
                        <span className="num">{id.lastLoginMs > 0 ? when(id.lastLoginMs) : "—"}</span>
                    </Fact>
                    <Fact label="Last logout">
                        <span className="num">
                            {id.online ? "—" : id.lastLogoutMs > 0 ? ago(id.lastLogoutMs, now) : "—"}
                            {!id.online && id.lastWorld != null && ` · W${id.lastWorld}`}
                        </span>
                    </Fact>
                    {s && (
                        <Fact label="Saved">
                            <span className="num">{s.savedAtMs > 0 ? ago(s.savedAtMs, now) : "—"}</span>
                        </Fact>
                    )}
                    {s && (
                        <Fact label="Blocks">
                            {[
                                s.privacy.blockChat ? "chat" : null,
                                s.privacy.blockPrivate ? "private" : null,
                                s.privacy.blockTrade ? "trade" : null,
                                s.privacy.blockDuel ? "duel" : null,
                            ]
                                .filter((b) => b != null)
                                .join(", ") || "—"}
                        </Fact>
                    )}
                    {id.creationIp != null && (
                        <Fact label="Created from">
                            <span className="num">{id.creationIp}</span>
                        </Fact>
                    )}
                    {id.lastIp != null && (
                        <Fact label="Last IP">
                            <span className="num">{id.lastIp}</span>
                        </Fact>
                    )}
                </div>
            </section>
            <div className="st-cgrid">
                <Where
                    p={p}
                    at={view ? {x: view.x, z: view.y} : null}
                    realms={realms}
                    realm={realmRow}
                    live={live}
                    onTeleport={teleport}
                />
                {s && view && (
                    <Panels
                        view={view}
                        questPoints={s.questPoints}
                        facts={facts}
                        combatLevel={live?.combat ?? id.combatLevel}
                        traits={traits}
                        edit={edit}
                    />
                )}
            </div>
            <Saved p={p} view={view} facts={facts} npcs={npcs} edit={edit} />
            <Logs realm={realm} name={id.account} staff={id.rank < USER} facts={facts} capabilities={capabilities} />
            <EditBar editor={editor} problem={<Problem error={editor.error} />} />
        </>
    );
}
