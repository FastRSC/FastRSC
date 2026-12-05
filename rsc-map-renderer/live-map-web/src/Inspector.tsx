import {memo, type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react";
import {
    copyWithFlash,
    type CardRow,
    drawPortrait,
    fetchDoorData,
    fetchScenery,
    FLOOR_NAME,
    Icon,
    ITEM_GAME_SCALE,
    ItemIcon,
    type ItemAtlasIndex,
    type LitRoute,
    type MapEntity,
    npcDetailRows,
    idRow,
    type NpcDefInfo,
    type OwnedRoute,
    type NpcSpawnInfo,
    type PickedEntity,
    type PickedItem,
    portrait,
    portraitNow,
    type PortraitImage,
    type PortraitSource,
    TRANSPORT_WORD,
    type TransportPlace,
    wornSlots,
    wholeThousands,
} from "@world3d";
import {getItemDefsFull, type BankSlot, type ItemDefFull} from "./api";
import {BankGrid, bankWorth} from "./BankGrid";
import {EquipmentDoll} from "./EquipmentDoll";
import {compact} from "./format";
import {HELD_NOTED, HELD_WIELDED, type HoldingsSource, useCardHoldings} from "./holdings";
import {GAME_ICON, INVENTORY_SLOTS, InventoryGrid, type PackCell, useItemAtlas} from "./ItemSlots";
import {Panel} from "./Panel";
import {RouteRows} from "./RouteRows";
import {type Settled, settled, useSettled} from "./settled";
import {objectDefs, useObjectDefs} from "./useObjectDefs";
import "./inspector.css";
import {PanelTabIcon} from "./PanelTabIcon";

const KIND_LABEL: Record<string, string> = {
    npc: "NPC",
    player: "Player",
    object: "Object",
    boundary: "Boundary",
    item: "Item",
    place: "Place",
};
const PORTRAIT_PX = 64;
// A tab's icon beside its label.
const TAB_ICON = 16;
// The share of a portrait's slot kept clear over a figure's head: 4 px of the 64.
const HEADROOM = 1 / 16;
const FLOOR_TILES = 944;

/** Where a tile is, its floor named when it is not the ground floor. */
/** A tile's row: shown with its floor's name off the ground floor, copied as its coordinates alone. */
function placeRow(label: string, x: number, z: number): CardRow {
    const floor = Math.floor(z / FLOOR_TILES);
    return {label, value: `${x}, ${z}` + (floor > 0 ? ` (${FLOOR_NAME[floor]})` : ""), copy: `${x}, ${z}`};
}

/**
 * What a pick is: a header (its sprite, name and a line of what it is) and rows of what is known of it, for NPCs,
 * players, ground items, scenery and boundaries alike, and what can be done with it: follow it, the host's own
 * `headActions` beside that, and `actions` under the rows, after copying a link to it.
 */
export function Inspector({
    pick,
    live,
    spawns,
    defs,
    routes,
    litRoute,
    onHoverRoute,
    onPickRoute,
    showNames,
    exactHits,
    holdings,
    worldReady,
    canFollow = false,
    following = false,
    onFollow,
    onCopyLink,
    headActions,
    actions,
    onClose,
}: {
    pick: PickedEntity;
    /** The picked NPC or player as the world shows it now, null once gone or for anything else. */
    live: MapEntity | null;
    spawns: readonly NpcSpawnInfo[];
    defs: ReadonlyMap<number, NpcDefInfo> | null;
    /** The pick's ways on, the transports it is the object, NPC or boundary of; empty for none. */
    routes: readonly OwnedRoute[];
    /** The way on lit on the map. */
    litRoute: LitRoute | null;
    onHoverRoute: (route: LitRoute | null) => void;
    onPickRoute: (route: LitRoute) => void;
    /** Whether a player is named by the pick when the world shows no name for it. */
    showNames: boolean;
    /** Whether a player's hits show, as a row of their own. */
    exactHits: boolean;
    /** The picked player's inventory and bank, shown while it is in the world; null for none. */
    holdings: HoldingsSource | null;
    /** Whether the world's first frame is in: until then, what is in it is not known to be gone. */
    worldReady: boolean;
    /** Whether the pick can be followed: a player, an NPC, or a still thing where it stands. */
    canFollow?: boolean;
    following?: boolean;
    onFollow?: () => void;
    /** Copies a link to the pick, confirming it at the button clicked; without it, the card offers none. */
    onCopyLink?: (button: HTMLElement) => void;
    /** The host's buttons in the card's head, before follow and close. */
    headActions?: ReactNode;
    /** The host's buttons under the rows, after the link's. */
    actions?: ReactNode;
    onClose: () => void;
}) {
    // The pile's item chosen, by what it is rather than its place: the pile re-sorts once the items' prices load.
    const [chosen, setChosen] = useState<PickedItem | null>(null);
    const pickKey = `${pick.kind}:${pick.at?.x ?? ""}:${pick.at?.z ?? ""}:${pick.npcId ?? ""}:${pick.serverIndex ?? ""}`;
    const [shownKey, setShownKey] = useState(pickKey);
    if (shownKey !== pickKey) {
        setShownKey(pickKey);
        setChosen(null);
    }
    const itemDefs = useItemDefsFull(pick.kind === "item" || pick.kind === "player");
    // What a pick's rows are read from, when it is not in yet: the card waits for it a moment, unseen, so it opens
    // with every row it will have rather than growing them as they come.
    const needs: Settled<unknown> | null =
        pick.kind === "item"
            ? itemDefsFull
            : pick.kind === "boundary"
              ? doorData
              : pick.kind === "object"
                ? objectDefs
                : null;
    const needed = useSettled(needs);
    // And the world, for what is in it: a link's pick is drawn once the world it names is in.
    const unseeded = !worldReady && (pick.kind === "npc" || pick.kind === "player" || pick.kind === "item");
    const waitingDefs = useWaitFor(needs != null && needed === undefined, pickKey, WAIT_MS);
    const waitingWorld = useWaitFor(unseeded, pickKey, SEED_MS);
    const waiting = waitingDefs || waitingWorld;
    const pile = useMemo(
        () => sortPile(pick.kind === "item" ? (pick.items ?? []) : [], itemDefs),
        [pick.kind, pick.items, itemDefs],
    );
    // By what it is: the pile is made anew as the world changes.
    const picked = chosen ? (pile.find((i) => sameItem(i, chosen)) ?? null) : null;
    const follow = canFollow && onFollow && (
        <button
            type="button"
            className={"btn ghost icon follow-toggle" + (following ? " on" : "")}
            aria-pressed={following}
            aria-label={following ? "Following" : "Follow"}
            onClick={onFollow}
        >
            <Icon name="follow" />
        </button>
    );
    const head = (headActions != null || follow) && (
        <>
            {headActions}
            {follow}
        </>
    );
    if (pick.kind === "item" && pile.length > 1 && picked == null) {
        return (
            <Panel label="Items" onClose={onClose} control="inspector" waiting={waiting} headActions={head}>
                <PileList pile={pile} at={pick.at ?? null} itemDefs={itemDefs} onPick={setChosen} />
            </Panel>
        );
    }
    const item = pick.kind === "item" ? (picked ?? pile.at(0) ?? null) : null;
    return (
        <Panel
            label={KIND_LABEL[pick.kind] ?? pick.kind}
            onClose={onClose}
            control="inspector"
            waiting={waiting}
            headActions={head}
        >
            {/* Every card is of one width whatever it shows (inspector.css): a long value wraps, a scrollbar coming as it
                grows takes its room from the card, not past it. */}
            <div data-kind={pick.kind}>
                {pick.kind === "item" && pile.length > 1 && (
                    <button type="button" className="btn ghost insp-back" onClick={() => setChosen(null)}>
                        <Icon name="back" />
                        {pile.length} items here
                    </button>
                )}
                {pick.kind === "place" ? (
                    <PlaceBody pick={pick} place={routes.at(0)?.place ?? null} />
                ) : item ? (
                    <ItemBody item={item} at={pick.at ?? null} itemDefs={itemDefs} />
                ) : pick.kind === "item" ? (
                    <>
                        <Hero source={null} name={pick.name ?? "Item"} sub="Gone" />
                        {pick.at && <DetailRows rows={[placeRow("at", pick.at.x, pick.at.z)]} />}
                    </>
                ) : pick.kind === "object" || pick.kind === "boundary" ? (
                    <SceneryBody pick={pick} />
                ) : (
                    <MobBody
                        pick={pick}
                        live={live}
                        spawns={spawns}
                        defs={defs}
                        showNames={showNames}
                        exactHits={exactHits}
                        itemDefs={itemDefs}
                        holdings={live ? holdings : null}
                    />
                )}
                {routes.length > 0 && (
                    <RouteRows
                        routes={routes}
                        lit={litRoute}
                        copyable
                        onHoverRoute={onHoverRoute}
                        onPickRoute={onPickRoute}
                    />
                )}
                {(onCopyLink != null || actions != null) && (
                    <div className="actions">
                        {onCopyLink && (
                            <button type="button" className="btn" onClick={(e) => onCopyLink(e.currentTarget)}>
                                <Icon name="link" />
                                Copy link
                            </button>
                        )}
                        {actions}
                    </div>
                )}
            </div>
        </Panel>
    );
}

/**
 * The header: the portrait's slot, the name and a line under it. The slot is there from the first frame for a figure
 * (an NPC or a player, a silhouette until its sprite is drawn, and where it has none) and for a source of any other
 * kind, empty until its sprite is drawn; a pick with no source has none.
 */
function Hero({
    source,
    figure = false,
    name,
    sub,
}: {
    source: PortraitSource | null;
    figure?: boolean;
    name: string;
    sub: string;
}) {
    const img = usePortrait(source);
    return (
        <div className="insp-hero">
            {(source != null || figure) && (
                <span className={"portrait" + (img === undefined ? " portrait-waiting" : "")} aria-hidden="true">
                    {img ? (
                        <PortraitCanvas img={img} box={PORTRAIT_PX} headroom={figure ? HEADROOM : 0} />
                    ) : (
                        figure && <Silhouette />
                    )}
                </span>
            )}
            <div>
                <h3>{name}</h3>
                {/* Its line always held, empty or not, so a state coming and going (in combat, out of sight) never
                    moves the name. */}
                <p aria-hidden={sub === "" || undefined}>{sub !== "" ? sub : "\u00a0"}</p>
            </div>
        </div>
    );
}

function MobBody({
    pick,
    live,
    spawns,
    defs,
    showNames,
    exactHits,
    itemDefs,
    holdings,
}: {
    pick: PickedEntity;
    live: MapEntity | null;
    spawns: readonly NpcSpawnInfo[];
    defs: ReadonlyMap<number, NpcDefInfo> | null;
    showNames: boolean;
    exactHits: boolean;
    itemDefs: Record<string, ItemDefFull> | null;
    holdings: HoldingsSource | null;
}) {
    const [tab, setTab] = useState<{of: string; tab: "player" | "bank"}>({of: "", tab: "player"});
    const {held, awaiting: awaitingHoldings} = useCardHoldings(holdings);
    // The inventory and bank, or while they are to come their slots at the size they will have.
    const holds = pick.kind === "player" && live != null && (held != null || awaitingHoldings);
    const bank = useMemo(
        (): BankSlot[] | null => held?.bank?.map(([id, amount], slot) => ({slot, id, amount})) ?? (held ? [] : null),
        [held],
    );
    const itemName = useCallback((id: number) => itemDefs?.[String(id)]?.name ?? "Item", [itemDefs]);
    const inCombat = live ? live.inCombat : pick.kind === "npc" ? false : pick.inCombat;
    // Once a player is seen wearing anything, its equipment tab stays, its slots dimmed as they empty: banking all of
    // it away does not take the tab, and the panel's height, with it. Before, the feed may not carry worn items.
    const who = `${pick.kind}:${pick.serverIndex ?? pick.name ?? ""}`;
    // Each pick opens on the player's tab.
    const shownTab = tab.of === who ? tab.tab : "player";
    const setShownTab = (t: "player" | "bank") => setTab({of: who, tab: t});
    const [woreFor, setWoreFor] = useState<string | null>(null);
    const wears = pick.kind === "player" && wornSlots(live?.worn).length > 0;
    if (wears && woreFor !== who) setWoreFor(who);
    // Only while the player is in the world: a pick it no longer holds shows no tab of what it last wore.
    const showEquipment = pick.kind === "player" && live != null && (wears || woreFor === who);
    const rows = useMemo((): CardRow[] => {
        if (pick.kind === "npc") {
            // Its type's id and spawn index are the world's static data, shown to everyone.
            return steadyNpcRows(npcDetailRows(pick, spawns, defs, live));
        }
        const out: CardRow[] = [];
        // Where it is and its hits, held as "—" while it is out of sight, so the card keeps its rows.
        out.push(live ? placeRow("at", live.x, live.z) : {label: "at", value: NONE});
        if (exactHits) {
            out.push(
                live?.hp != null && live.maxHp != null
                    ? {label: "hp", value: `${live.hp}/${live.maxHp}`}
                    : {label: "hp", value: NONE},
            );
        }
        if (live?.skulled) out.push({label: "skulled", value: "yes"});
        return out;
    }, [pick, live, spawns, defs, exactHits]);
    const def = pick.kind === "npc" && pick.npcId != null ? defs?.get(pick.npcId) : undefined;
    const name =
        pick.kind === "player"
            ? (live?.name ?? (showNames ? pick.name : null) ?? "Player")
            : (pick.name ?? (pick.kind === "npc" ? "NPC" : "Player"));
    const level =
        pick.kind === "npc"
            ? def?.attackable
                ? `Level ${def.combatLevel}`
                : null
            : live?.combatLvl != null
              ? `Level ${live.combatLvl}`
              : null;
    // A player gone from the view: in the wilderness, opted out or logged out, which the public is not told apart.
    const state = !live ? (pick.kind === "npc" ? "Not alive" : "Out of sight") : inCombat ? "In combat" : null;
    const sub = [level, state].filter(Boolean).join(" · ");
    const appearance = live?.appearance ?? pick.appearance;
    const source: PortraitSource | null =
        pick.kind === "npc" && pick.npcId != null
            ? {kind: "npc", id: pick.npcId}
            : pick.kind === "player" && appearance
              ? {kind: "player", appearance, bust: true}
              : null;
    const worn = pick.kind === "player" ? wornSlots(live?.worn) : [];
    return (
        <>
            <Hero source={source} figure name={name} sub={sub} />
            {holds && <CardTabs tab={shownTab} onTab={setShownTab} bank={bank} itemDefs={itemDefs} />}
            {holds ? (
                // The bank tab lies over the player's, which stays laid out under it: both tabs are its height, so a
                // switch never resizes the card.
                <div className="insp-panes">
                    <div className={"insp-pane" + (shownTab === "bank" ? " away" : "")} inert={shownTab === "bank"}>
                        <DetailRows rows={rows} />
                        {showEquipment && <EquipmentDoll worn={worn} defs={itemDefs ?? undefined} />}
                        <Inventory stacks={held ? (held.inv ?? []) : null} itemDefs={itemDefs} />
                    </div>
                    {shownTab === "bank" && (
                        <div className="insp-bank insp-pane-over">
                            <BankGrid bank={bank} defs={itemDefs ?? undefined} name={itemName} />
                        </div>
                    )}
                </div>
            ) : (
                <>
                    <DetailRows rows={rows} />
                    {showEquipment && <EquipmentDoll worn={worn} defs={itemDefs ?? undefined} />}
                </>
            )}
        </>
    );
}

/** The card's two tabs: the player, and its bank with how many stacks it holds and their worth, once it is known. */
function CardTabs({
    tab,
    onTab,
    bank,
    itemDefs,
}: {
    tab: "player" | "bank";
    onTab: (t: "player" | "bank") => void;
    bank: readonly BankSlot[] | null;
    itemDefs: Record<string, ItemDefFull> | null;
}) {
    const worth = useMemo(() => (itemDefs && bank ? bankWorth(bank, itemDefs) : 0), [bank, itemDefs]);
    return (
        <div className="tabs insp-tabs" role="tablist">
            <button
                type="button"
                role="tab"
                aria-selected={tab === "player"}
                className={"tab" + (tab === "player" ? " on" : "")}
                onClick={() => onTab("player")}
            >
                <PanelTabIcon kind="inventory" box={TAB_ICON} />
                Player
            </button>
            <button
                type="button"
                role="tab"
                aria-selected={tab === "bank"}
                className={"tab" + (tab === "bank" ? " on" : "")}
                onClick={() => onTab("bank")}
            >
                <PanelTabIcon kind="bank" box={TAB_ICON} />
                Bank
            </button>
            <span className="spacer" />
            {tab === "bank" && bank && (
                <span className="insp-tab-meta">
                    <span className="mono">{wholeThousands(bank.length)}</span>
                    {worth > 0 && (
                        <>
                            <span className="mono">{compact(worth)}</span>
                            <span className="unit">gp</span>
                        </>
                    )}
                </span>
            )}
        </div>
    );
}

/**
 * The inventory as the game lays it out, under its heading; not yet known (null), every slot empty and its count kept to
 * its place, so the stacks fill in place.
 */
const Inventory = memo(function Inventory({
    stacks,
    itemDefs,
}: {
    stacks: readonly number[][] | null;
    itemDefs: Record<string, ItemDefFull> | null;
}) {
    const cells = useMemo(
        () =>
            stacks?.map(([id, amount, bits]): PackCell => ({
                id,
                amount,
                worn: (bits & HELD_WIELDED) !== 0,
                noted: (bits & HELD_NOTED) !== 0,
            })) ?? null,
        [stacks],
    );
    const name = useCallback((id: number) => itemDefs?.[String(id)]?.name ?? "Item", [itemDefs]);
    return (
        <div className="insp-inventory" role="group" aria-label="Inventory">
            <div className="section-label insp-section">
                <span>Inventory</span>
                <span className="mono" style={cells == null ? {visibility: "hidden"} : undefined}>
                    {cells?.length ?? 0}/{INVENTORY_SLOTS}
                </span>
            </div>
            <InventoryGrid items={cells} defs={itemDefs ?? undefined} name={name} />
        </div>
    );
});

/** A row's value for what is not there now: shown, never copied. */
const NONE = "—";

/**
 * An NPC's rows with where it stands and its hits always among them, "—" while it is not alive, and without the fight's
 * row or its combat level, which the line under its name says: the card keeps its rows as it fights, dies and respawns.
 */
function steadyNpcRows(rows: CardRow[]): CardRow[] {
    const out = rows.filter((r) => r.label !== "state" && !(r.label === "combat" && /^\d+$/.test(r.value)));
    const after = out.findIndex((r) => r.label === "id");
    for (const [i, label] of ["at", "hp"].entries()) {
        if (!out.some((r) => r.label === label)) out.splice(after + 1 + i, 0, {label, value: NONE});
    }
    return out;
}

/** A pile's items, the most valuable stack first. */
function sortPile(items: readonly PickedItem[], defs: Record<string, ItemDefFull> | null): PickedItem[] {
    const worth = (i: PickedItem) => (defs?.[String(i.id)]?.basePrice ?? 0) * Math.max(1, i.amount);
    return [...items].sort((a, b) => worth(b) - worth(a) || b.amount - a.amount);
}

function itemName(i: PickedItem, defs: Record<string, ItemDefFull> | null): string {
    return i.name ?? defs?.[String(i.id)]?.name ?? "Item";
}

function PileList({
    pile,
    at,
    itemDefs,
    onPick,
}: {
    pile: PickedItem[];
    at: {x: number; z: number} | null;
    itemDefs: Record<string, ItemDefFull> | null;
    onPick: (item: PickedItem) => void;
}) {
    const atlas = useItemAtlas();
    return (
        <>
            <div className="insp-hero">
                <div>
                    <h3>{pile.length} items</h3>
                    {at && <p>{placeRow("at", at.x, at.z).value}</p>}
                </div>
            </div>
            <div className="insp-pile" role="listbox" aria-label="Items here">
                {pile.map((it, i) => (
                    <button type="button" key={i} className="list-row pile-row" onClick={() => onPick(it)}>
                        <span className="pile-icon">
                            <GameIcon atlas={atlas} id={it.id} />
                        </span>
                        <span className="grow">
                            {itemName(it, itemDefs)}
                            {it.noted && <small className="noted">noted</small>}
                        </span>
                        <span className="meta">{it.amount > 1 ? wholeThousands(it.amount) : ""}</span>
                    </button>
                ))}
            </div>
        </>
    );
}

function ItemBody({
    item,
    at,
    itemDefs,
}: {
    item: PickedItem;
    at: {x: number; z: number} | null;
    itemDefs: Record<string, ItemDefFull> | null;
}) {
    const name = itemName(item, itemDefs);
    const rows: CardRow[] = [];
    if (item.amount > 1) rows.push({label: "amount", value: wholeThousands(item.amount), copy: String(item.amount)});
    if (item.noted) rows.push({label: "noted", value: "yes"});
    if (item.privateItem) rows.push({label: "seen by", value: "its owner only"});
    if (at) rows.push(placeRow("at", at.x, at.z));
    const price = itemDefs?.[String(item.id)]?.basePrice;
    if (price != null && price > 0) rows.push({label: "value", value: wholeThousands(price), copy: String(price)});
    const ids = idRow(item.id);
    if (ids) rows.push(ids);
    const sub = [
        item.amount > 1 ? `Stack of ${wholeThousands(item.amount)}` : item.noted ? "Noted" : "",
        item.privateItem ? "Private" : "",
    ]
        .filter((s) => s !== "")
        .join(" · ");
    return (
        <>
            <Hero source={{kind: "item", id: item.id}} name={name} sub={sub} />
            <DetailRows rows={rows} />
        </>
    );
}

function SceneryBody({pick}: {pick: PickedEntity}) {
    const objectDefs = useObjectDefs();
    const doors = useDoorDefs(pick.kind === "boundary");
    const sameOnFloor = useSameOnFloor(pick.kind === "object" ? pick.npcId : null, pick.foot?.z0 ?? pick.at?.z);
    const isObject = pick.kind === "object";
    const def = isObject && pick.npcId != null ? objectDefs.get(pick.npcId) : undefined;
    const door = !isObject && pick.npcId != null ? doors?.get(pick.npcId) : undefined;
    const actions = [def?.cmd1 ?? door?.cmd1, def?.cmd2 ?? door?.cmd2].filter(
        (c): c is string => !!c && c.toLowerCase() !== "walkto" && c.toLowerCase() !== "examine",
    );
    const rows: CardRow[] = [];
    if (actions.length > 0) rows.push({label: "actions", value: actions.join(" · "), copy: actions.join(", ")});
    let sub = "";
    if (isObject && pick.foot) {
        const w = pick.foot.x1 - pick.foot.x0 + 1;
        const h = pick.foot.z1 - pick.foot.z0 + 1;
        const turned = def != null && w !== h && w === def.h && h === def.w;
        sub = `${w}×${h}`;
        rows.push({label: "size", value: `${w}×${h}` + (turned ? " (turned)" : ""), copy: `${w}, ${h}`});
        rows.push(placeRow("at", pick.foot.x0, pick.foot.z0));
    } else if (pick.at) {
        rows.push(placeRow("at", pick.at.x, pick.at.z));
    }
    if (!isObject) {
        sub = actions.some((a) => /^(open|close)$/i.test(a)) ? "Door" : "Wall";
    }
    // Its row from the first frame, its count filled in as the placements come.
    if (isObject) {
        rows.push(
            sameOnFloor == null
                ? {label: "on floor", value: ""}
                : {label: "on floor", value: wholeThousands(sameOnFloor), copy: String(sameOnFloor)},
        );
    }
    const ids = idRow(pick.npcId);
    if (ids) rows.push(ids);
    const source: PortraitSource | null =
        isObject && pick.npcId != null ? {kind: "object", id: pick.npcId, dir: pick.dir ?? 0} : null;
    return (
        <>
            <Hero source={source} name={pick.name ?? (isObject ? "Object" : "Wall")} sub={sub} />
            <DetailRows rows={rows} />
        </>
    );
}

/** A tile with ways on and nothing to hold them, an object, NPC or boundary: its name and what kind of crossing it is. */
function PlaceBody({pick, place}: {pick: PickedEntity; place: TransportPlace | null}) {
    const source: PortraitSource | null = place?.object
        ? {kind: "object", id: place.object.id, dir: place.object.dir}
        : null;
    return <Hero source={source} name={pick.name ?? "Place"} sub={place ? TRANSPORT_WORD[place.kind] : ""} />;
}

const scenery = settled(fetchScenery);
const doorData = settled(() => fetchDoorData());
const itemDefsFull = settled(getItemDefsFull);

/** How many of object `id` are placed on the floor of tile row `z` (absolute); null until known. */
function useSameOnFloor(id: number | null, z: number | undefined): number | null {
    const all = useSettled(id != null && z != null ? scenery : null);
    return useMemo(() => {
        if (!all || id == null || z == null) return null;
        const floor = Math.floor(z / FLOOR_TILES);
        return all.filter((p) => p.id === id && p.floor === floor).length;
    }, [all, id, z]);
}

function useDoorDefs(want: boolean): ReadonlyMap<number, {cmd1?: string; cmd2?: string}> | null {
    return useSettled(want ? doorData : null)?.defs ?? null;
}

function useItemDefsFull(want: boolean): Record<string, ItemDefFull> | null {
    return useSettled(want ? itemDefsFull : null) ?? null;
}

/**
 * The source's portrait: one made already shows in the first frame, and while another is made (a player's look
 * changed as it wields or banks) the last one stays, so the slot never empties between them. Undefined while the
 * first is made; null for no source, or one with no sprite.
 */
function usePortrait(source: PortraitSource | null): PortraitImage | null | undefined {
    const key = source ? JSON.stringify(source) : "";
    const now = source ? portraitNow(source) : null;
    const [last, setLast] = useState<{key: string; img: PortraitImage | null} | null>(null);
    useEffect(() => {
        if (!source || now !== undefined) return;
        let alive = true;
        void portrait(source).then((p) => {
            if (alive) setLast({key, img: p});
        });
        return () => {
            alive = false;
        };
        // The key stands for the source.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [key, now]);
    if (!source) return null;
    if (now !== undefined) return now;
    return last?.key === key ? last.img : (last?.img ?? undefined);
}

// How long a card waits, unseen, for what its rows are read from, and for the world a link's pick is in, before it
// shows without them.
const WAIT_MS = 400;
const SEED_MS = 2000;

/** Whether `pending` is still to be waited for: until it is not, or for `ms` from when `key` began. */
function useWaitFor(pending: boolean, key: string, ms: number): boolean {
    const [gaveUp, setGaveUp] = useState<string | null>(null);
    useEffect(() => {
        if (!pending) return;
        const t = setTimeout(() => setGaveUp(key), ms);
        return () => clearTimeout(t);
    }, [pending, key, ms]);
    return pending && gaveUp !== key;
}

function sameItem(a: PickedItem, b: PickedItem): boolean {
    return a.id === b.id && a.amount === b.amount && a.noted === b.noted && a.privateItem === b.privateItem;
}

function PortraitCanvas({img, box, headroom = 0}: {img: PortraitImage; box: number; headroom?: number}) {
    const ref = useRef<HTMLCanvasElement>(null);
    // Drawn before the browser paints, so a new image never shows a frame of an empty canvas.
    useLayoutEffect(() => {
        if (ref.current) drawPortrait(ref.current, img, box, window.devicePixelRatio || 1, headroom);
    }, [img, box, headroom]);
    return <canvas ref={ref} style={{width: box, height: box}} aria-hidden="true" />;
}

/** A figure's head and shoulders, in the portrait's slot while its sprite is to come or where it has none. */
function Silhouette() {
    return (
        <svg className="silhouette" viewBox="0 0 64 64" aria-hidden="true">
            <circle cx="32" cy="25" r="11" />
            <path d="M12 60c0-12 9-20 20-20s20 8 20 20z" />
        </svg>
    );
}

/** An item's sprite at the game's size; nothing while it has none. */
function GameIcon({atlas, id}: {atlas: ItemAtlasIndex | null; id: number}) {
    return atlas?.frames.has(id) ? <ItemIcon atlas={atlas} id={id} box={GAME_ICON} maxScale={ITEM_GAME_SCALE} /> : null;
}

/**
 * Rows of what is known of a pick, a label and its value on one line each, the value copied by a click; an empty value
 * is one to come, its place kept.
 */
function DetailRows({rows}: {rows: readonly CardRow[]}) {
    if (rows.length === 0) return null;
    return (
        <dl className="kv">
            {rows.map((r) => (
                <div key={r.label}>
                    <dt>{r.label}</dt>
                    {r.value === "" || r.value === NONE ? (
                        <dd>{r.value === NONE ? NONE : <span className="value-waiting" />}</dd>
                    ) : (
                        <dd className="copyable" onClick={(e) => copyWithFlash(r.copy ?? r.value, e.currentTarget)}>
                            {r.value}
                        </dd>
                    )}
                </div>
            ))}
        </dl>
    );
}
