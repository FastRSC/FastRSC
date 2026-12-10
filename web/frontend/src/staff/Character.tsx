import {lazy, type ReactNode, Suspense, useEffect, useMemo, useState} from "react";
import {BankGrid} from "@livemap/BankGrid";
import {EquipmentDoll} from "@livemap/EquipmentDoll";
import {InventoryGrid, type ItemFacts, type PackCell} from "@livemap/ItemGrid";
import {PanelTabIcon} from "@livemap/PanelTabIcon";
import {questStageLabel} from "@livemap/quests";
import type {StatsSkill} from "@livemap/StatsPanel";
import {fetchNpcDefs, setAssetRoot} from "@world3d/api";
import {WORN_SLOTS, type WornSlot} from "@world3d/wornSlots";
import type {Realm} from "../home/api";
import {useItemFacts, wornItems} from "../home/CharacterDetail";
import {PageIcon} from "../home/icons";
import {ago, skillNames, sortClick, type Sort} from "../home/logic";
import {num} from "../home/numbers";
import {RealmMap} from "../home/RealmMap";
import {follow, useHoldPage} from "../home/router";
import {SkFill} from "../home/Skeleton";
import {PhoneSort, SortHead} from "../home/SortHead";
import {useNow, useOnce} from "../home/useData";
import {
    type Box,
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
} from "./api";
import {ActionRows, actionPage, Failed, firstToCome, Head, More, usePages, when} from "./common";
import {drafted, type ItemRule, type Rules, type Shown} from "./draft";
import {
    anyPower,
    CacheEdit,
    type EditCell,
    EditBar,
    type Editor,
    type EditPowers,
    editPowers,
    QuestStage,
    useEditor,
} from "./Edits";
import {
    bankCellAt,
    DollEdit,
    FatigueFact,
    GridEdit,
    packCellAt,
    stageTile,
    StatsEdit,
    type Tile,
    TileFact,
} from "./InPlace";
import {followOnSite} from "../live/mapLink";
import {
    ACTION_COLUMNS,
    ACTIONS_FIRST,
    CACHE_COLUMNS,
    CACHE_FIRST,
    characterHref,
    followAddress,
    followCamera,
    HANDOVER_COLUMNS,
    HANDOVERS_FIRST,
    KILL_COLUMNS,
    KILLS_FIRST,
    playerHref,
    QUEST_COLUMNS,
    QUESTS_FIRST,
    sessionColumns,
    SESSIONS_FIRST,
    sortCache,
    sortKills,
    sortQuests,
    type ActionSort,
    type HandoverSort,
    type SessionSort,
} from "./logic";
import {SessionList} from "./Player";
import {ACTION_COLS, RowsToCome} from "./toCome";

/** `Player.MAX_FATIGUE`, which the client shows as 100% (Player.java:109). */
const MAX_FATIGUE = 150000;

const IRON = ["—", "Ironman", "Ultimate", "Hardcore"];

/** The fatigue as the client shows it, in whole per cent. */
const fatiguePercent = (fatigue: number) =>
    Math.floor((Math.min(Math.max(fatigue, 0), MAX_FATIGUE) * 100) / MAX_FATIGUE);

/** The page in its editing mode: what the viewer may edit, the editor, and whether the character is online. */
interface Editing {
    powers: EditPowers;
    editor: Editor;
    online: boolean;
}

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

function Fact({label, children}: {label: string; children: ReactNode}) {
    return (
        <div>
            <small>{label}</small>
            <b>{children}</b>
        </div>
    );
}

type PanelTab = "stats" | "inventory" | "equipment" | "bank";
const PANELS: {key: PanelTab; label: string}[] = [
    {key: "stats", label: "Stats"},
    {key: "inventory", label: "Inventory"},
    {key: "equipment", label: "Equipment"},
    {key: "bank", label: "Bank"},
];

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

const NO_ITEM: ItemRule = {stackable: false, slot: null, blocks: []};

/** The realm's rules a draft reads: its items' stacking and slots, and whether worn items go to an equipment tab. */
function draftRules(facts: ItemFacts | undefined, equipmentTab: boolean): Rules {
    const slot = (name: string | undefined) => {
        const i = WORN_SLOTS.indexOf(name as WornSlot);
        return i < 0 ? null : i;
    };
    return {
        item: (id) => {
            const d = facts?.[String(id)];
            if (!d) return NO_ITEM;
            return {
                stackable: d.stackable === true,
                slot: slot(d.slot),
                blocks: (d.blocks ?? []).map(slot).filter((b) => b != null),
            };
        },
        equipmentTab,
        levelLimit: 99,
    };
}

/** The game's own panels of the character, as `view` shows it. */
function Panels({
    view,
    questPoints,
    facts,
    combatLevel,
    edit,
}: {
    view: Shown;
    questPoints: number;
    facts: ItemFacts | undefined;
    combatLevel: number;
    edit: Editing | null;
}) {
    const [tab, setTab] = useState<PanelTab>("stats");
    const skills = useMemo<StatsSkill[]>(() => {
        const names = skillNames(view.skills.length);
        return view.skills.map((k, i) => ({
            key: names[i] ?? `skill${i}`,
            level: k.current,
            maxLevel: k.max,
            xp: k.experience,
        }));
    }, [view]);
    const fatigue = view.fatigue;
    const inventory = useMemo<PackCell[]>(
        () => view.inventory.map((h) => ({id: h.item, amount: h.amount, worn: h.worn, noted: h.noted})),
        [view],
    );
    const bank = useMemo(() => view.bank.map((h, slot) => ({slot, id: h.item, amount: h.amount})), [view]);
    const worn = useMemo(
        () =>
            wornItems(
                [...inventory.filter((c) => c.worn), ...view.equipment.map((e) => ({id: e.item, amount: e.amount}))],
                facts,
            ),
        [inventory, view, facts],
    );
    const itemName = (id: number) => facts?.[String(id)]?.name ?? "Item";
    const names = useMemo(() => skillNames(view.skills.length), [view]);
    const packCells = useMemo<EditCell[]>(
        () => inventory.map((c, slot) => ({slot, item: c.id, amount: c.amount, noted: c.noted, worn: c.worn})),
        [inventory],
    );
    const wornCells = useMemo<EditCell[]>(
        () => view.equipment.map((e) => ({slot: e.slot, item: e.item, amount: e.amount, noted: e.noted})),
        [view],
    );
    // What the doll's slot shows, as `worn` puts it there: the last worn stack whose item names the slot.
    const wornAt = (slot: WornSlot): {box: Box; cell: EditCell} | null => {
        const all: {box: Box; cell: EditCell}[] = [
            ...packCells.filter((_, i) => inventory[i]?.worn).map((cell) => ({box: "inventory" as const, cell})),
            ...wornCells.map((cell) => ({box: "equipment" as const, cell})),
        ];
        return all.filter((w) => facts?.[String(w.cell.item)]?.slot === slot).at(-1) ?? null;
    };
    const items = edit?.powers.items === true;
    const spawn = edit?.powers.spawn === true;
    return (
        <section className="card st-card st-panels">
            <div className="cd-tabs" role="tablist" aria-label="Panels">
                {PANELS.map((t) => (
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
            <div className="cd-panes st-panes">
                <section className={"cd-pane" + (tab === "stats" ? " on" : "")} aria-label="Stats">
                    <h3 className="cd-pane-title">Stats</h3>
                    <StatsEdit
                        skills={skills}
                        names={names}
                        questPoints={questPoints}
                        fatiguePercent={fatiguePercent(fatigue)}
                        combatLevel={combatLevel}
                        stats={edit?.powers.stats === true}
                        fatigue={edit?.powers.fatigue === true}
                        editor={edit?.editor ?? null}
                    />
                </section>
                <section className={"cd-pane" + (tab === "inventory" ? " on" : "")} aria-label="Inventory">
                    <h3 className="cd-pane-title">Inventory</h3>
                    <GridEdit
                        box="inventory"
                        cellAt={packCellAt(packCells)}
                        spawn={spawn}
                        facts={facts}
                        online={edit?.online === true}
                        editor={items ? edit.editor : null}
                        force={edit?.powers.forceEquip === true}
                    >
                        {(open) => <InventoryGrid items={inventory} defs={facts} name={itemName} onClick={open} />}
                    </GridEdit>
                </section>
                <section className={"cd-pane cd-equipment" + (tab === "equipment" ? " on" : "")} aria-label="Equipment">
                    <h3 className="cd-pane-title">Equipment</h3>
                    <DollEdit
                        wornAt={wornAt}
                        facts={facts}
                        online={edit?.online === true}
                        editor={items ? edit.editor : null}
                        force={edit?.powers.forceEquip === true}
                    >
                        {(open) => <EquipmentDoll worn={worn} defs={facts} onClick={open} />}
                    </DollEdit>
                </section>
                <section className={"cd-pane insp-bank" + (tab === "bank" ? " on" : "")} aria-label="Bank">
                    <h3 className="cd-pane-title">Bank</h3>
                    <GridEdit
                        box="bank"
                        cellAt={bankCellAt(bank)}
                        spawn={spawn}
                        facts={facts}
                        online={edit?.online === true}
                        editor={items ? edit.editor : null}
                    >
                        {(open) => <BankGrid bank={bank} defs={facts} name={itemName} onClick={open} />}
                    </GridEdit>
                </section>
            </div>
        </section>
    );
}

type DataTab = "quests" | "cache" | "kills" | "presets";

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
    const [tab, setTab] = useState<DataTab>("quests");
    const [picked, setPicked] = useState<string | null>(null);
    const [questSort, setQuestSort] = useState(QUESTS_FIRST);
    const [cacheSort, setCacheSort] = useState(CACHE_FIRST);
    const [killSort, setKillSort] = useState(KILLS_FIRST);
    if (!s) return null;
    const tabs: {key: DataTab; label: string}[] = [
        {key: "quests", label: "Quests"},
        {key: "cache", label: "Cache"},
        {key: "kills", label: "Kills"},
        {key: "presets", label: "Presets"},
    ];
    const stages = new Map((view?.quests ?? s.quests).map((q) => [q.id, q.stage]));
    const cache = view?.cache ?? s.cache;
    const quests = sortQuests(
        (p.questList ?? []).map((q) => ({...q, stage: stages.get(q.quest) ?? 0})),
        questSort,
    );
    const npcName = (npc: number) => npcs.get(npc) ?? `NPC ${npc}`;
    const itemName = (id: number) => facts?.[String(id)]?.name ?? "Item";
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
                            onClick={() => setTab(t.key)}
                        >
                            {t.label}
                        </button>
                    ))}
                </div>
                {tab === "quests" && <PhoneSort columns={QUEST_COLUMNS} sort={questSort} onSort={setQuestSort} />}
                {tab === "cache" && <PhoneSort columns={CACHE_COLUMNS} sort={cacheSort} onSort={setCacheSort} />}
                {tab === "kills" && <PhoneSort columns={KILL_COLUMNS} sort={killSort} onSort={setKillSort} />}
            </div>
            {tab === "quests" && (
                <>
                    <SortHead
                        className="st-thead st-quests"
                        columns={QUEST_COLUMNS}
                        sort={questSort}
                        rest={0}
                        onSort={(c) => setQuestSort(sortClick(questSort, c.key, c.desc ?? false))}
                    />
                    {quests.map((q) => {
                        const stage = q.stage;
                        const cells = (
                            <>
                                <span className={stage < 0 ? "good" : stage === 0 ? "muted" : ""}>{q.name}</span>
                                <span className="num muted r">{q.questPoints}</span>
                                <span className="num r">{questStageLabel(stage)}</span>
                            </>
                        );
                        if (!edit?.powers.quests) {
                            return (
                                <div key={q.quest} className="st-row st-quests">
                                    {cells}
                                </div>
                            );
                        }
                        const on = picked === `q${q.quest}`;
                        return (
                            <div key={q.quest}>
                                <button
                                    type="button"
                                    className={"st-row st-quests st-pick" + (on ? " on" : "")}
                                    aria-pressed={on}
                                    onClick={() => setPicked(on ? null : `q${q.quest}`)}
                                >
                                    {cells}
                                </button>
                                {on && (
                                    <QuestStage
                                        key={stage}
                                        quest={q.quest}
                                        name={q.name}
                                        stage={stage}
                                        editor={edit.editor}
                                    />
                                )}
                            </div>
                        );
                    })}
                </>
            )}
            {tab === "cache" && (
                <>
                    <SortHead
                        className="st-thead st-cache"
                        columns={CACHE_COLUMNS}
                        sort={cacheSort}
                        rest={0}
                        onSort={(c) => setCacheSort(sortClick(cacheSort, c.key, c.desc ?? false))}
                    />
                    {sortCache(cache, cacheSort).map((c) => {
                        const cells = (
                            <>
                                <span className="num">{c.key}</span>
                                <span className="muted">{c.type}</span>
                                <span className="num r">{c.value}</span>
                            </>
                        );
                        if (!edit?.powers.cache) {
                            return (
                                <div key={c.key} className="st-row st-cache">
                                    {cells}
                                </div>
                            );
                        }
                        const on = picked === `c${c.key}`;
                        return (
                            <div key={c.key}>
                                <button
                                    type="button"
                                    className={"st-row st-cache st-pick" + (on ? " on" : "")}
                                    aria-pressed={on}
                                    onClick={() => setPicked(on ? null : `c${c.key}`)}
                                >
                                    {cells}
                                </button>
                                {on && <CacheEdit key={c.value} entry={c} editor={edit.editor} />}
                            </div>
                        );
                    })}
                    {cache.length === 0 && <div className="st-empty muted">—</div>}
                    {edit?.powers.cache && <CacheEdit entry={null} editor={edit.editor} />}
                </>
            )}
            {tab === "kills" && (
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
            )}
            {tab === "presets" && (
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
            )}
        </section>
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
    useEffect(() => {
        if (root != null) setAssetRoot(root, true);
    }, [root]);
    const facts = useItemFacts(root);
    const npcs = useNpcNames(root);
    const p = page.data;
    const live = useLive(realm, name, capabilities.includes("character"));
    const powers = useMemo(() => editPowers(capabilities), [capabilities]);
    const [editing, setEditing] = useState(false);
    const editor = useEditor(realm, name, page.reload);
    const unsaved = editor.drafts.length > 0;
    useHoldPage(unsaved ? "Discard the unsaved changes?" : null);
    const state = page.data?.state ?? null;
    const shown = useMemo(() => (state ? shownOf(state, live) : null), [state, live]);
    const tab = page.data?.equipmentTab ?? (shown != null && shown.equipment.length > 0);
    const rules = useMemo(() => draftRules(facts, tab), [facts, tab]);
    const view = useMemo(
        () =>
            shown
                ? drafted(
                      shown,
                      editor.drafts.map((d) => d.edit),
                      rules,
                  )
                : null,
        [shown, editor.drafts, rules],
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
                    {s && (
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
            <EditBar editor={editor} />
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
                        edit={edit}
                    />
                )}
            </div>
            <Saved p={p} view={view} facts={facts} npcs={npcs} edit={edit} />
            <Logs realm={realm} name={id.account} staff={id.rank < USER} facts={facts} capabilities={capabilities} />
        </>
    );
}
