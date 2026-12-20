import {type MouseEvent, type ReactNode, useCallback, useMemo, useState} from "react";
import {type UsedItem, Tooltip} from "@rsc-map-renderer/world3d";
import {type BotPanelState, type InventoryItem, type ItemDefs, type SkillState} from "./api";
import {BankGrid} from "./BankGrid";
import {entry} from "./lookup";
import {arravGang, arravGangClass, questCompleted, questStageClass, questStageLabel} from "./quests";
import {GameMenu, type GameMenuAt, type GameMenuEntry} from "./GameMenu";
import {INVENTORY_SLOTS, InventoryGrid, type PackCell, useItemDefsFull} from "./ItemSlots";
import {StatsPanel} from "./StatsPanel";

const SKILL_ORDER = [
    "ATTACK",
    "DEFENSE",
    "STRENGTH",
    "HITS",
    "RANGED",
    "PRAYER",
    "MAGIC",
    "COOKING",
    "WOODCUTTING",
    "FLETCHING",
    "FISHING",
    "FIREMAKING",
    "CRAFTING",
    "SMITHING",
    "MINING",
    "HERBLAW",
    "AGILITY",
    "THIEVING",
    "RUNECRAFT",
    "HARVESTING",
];

const SKILL_LABEL: Record<string, string> = {
    DEFENSE: "Defense",
    HITS: "Hits",
    HERBLAW: "Herblaw",
    RUNECRAFT: "Runecraft",
};

/** A skill's name as the game writes it: "Woodcutting" for WOODCUTTING. */
export function skillLabel(name: string): string {
    return SKILL_LABEL[name] ?? name.charAt(0) + name.slice(1).toLowerCase();
}

function itemName(defs: ItemDefs, id: number): string {
    return defs[String(id)] ?? `item ${id}`;
}

function combatLevel(skills: Record<string, SkillState>): number {
    const lvl = (name: string) => entry(skills, name)?.maxLevel ?? 1;
    const attack = lvl("ATTACK") + lvl("STRENGTH");
    const defense = lvl("DEFENSE") + lvl("HITS");
    const ranged = lvl("RANGED");
    const mage = (lvl("PRAYER") + lvl("MAGIC")) / 8;
    const level = attack < ranged * 1.5 ? (2 * defense + 3 * ranged) / 8 + mage : (attack + defense) / 4 + mage;
    return Math.floor(level);
}

/** A tab of a side panel, drawn only while it is open. */
export interface PanelTab {
    key: string;
    label: string;
    render: () => ReactNode;
}

/** What an inventory item's menu asks the bot to do with it. */
export type ItemAction = "item_command" | "item_wield" | "item_unwield" | "item_drop" | "use_item_on_item";

/** Lets a viewer act with the bot's items through each one's right-click menu; a left click does nothing. */
export interface InventoryControl {
    /** The item a "Use" waits to be used with, or null. */
    useItem: UsedItem | null;
    onUseItemChange: (u: UsedItem | null) => void;
    /** `item` is the stack acted on, its bank notes when `noted`; `targetId` is the other item of a `use_item_on_item`. */
    act: (action: ItemAction, item: {id: number; noted: boolean}, targetId?: number) => void;
}

export interface BotPanelProps {
    username: string;
    /** Undefined until it arrives. */
    state: BotPanelState | undefined;
    /** Shown over the tabs' bodies instead of the "loading…" line, while `state` is undefined. */
    status?: ReactNode;
    error?: string | null;
    /** After the name in the head. */
    badges?: ReactNode;
    /** The bot's script, as a class name; shown without its package. */
    script?: string | null;
    /** What the bot is doing, in a box of its own; no box when undefined. */
    description?: string | null;
    itemDefs: ItemDefs;
    /** Under the skills. */
    statsExtra?: ReactNode;
    /** Over the quests. */
    questsExtra?: ReactNode;
    /** In place of the bank's slots. */
    bankNote?: ReactNode;
    inventoryControl?: InventoryControl;
    /** After the stats, inventory, bank and quests tabs. */
    tabs?: PanelTab[];
    /** Under the body. */
    dock?: ReactNode;
    onClose: () => void;
}

const NO_TABS: PanelTab[] = [];

type CoreTab = "stats" | "inventory" | "bank" | "quests";

const CORE_TABS: {key: CoreTab; label: string}[] = [
    {key: "stats", label: "stats"},
    {key: "inventory", label: "inv"},
    {key: "bank", label: "bank"},
    {key: "quests", label: "quests"},
];

/** A bot's side panel: its skills, inventory, bank and quests, each a tab, and any tabs a page adds. */
export function BotPanel({
    username,
    state,
    status,
    error,
    badges,
    script,
    description,
    itemDefs,
    statsExtra,
    questsExtra,
    bankNote,
    inventoryControl,
    tabs = NO_TABS,
    dock,
    onClose,
}: BotPanelProps) {
    const [picked, setPicked] = useState<string>("stats");
    const extra = tabs.find((t) => t.key === picked);
    const tab = extra || CORE_TABS.some((t) => t.key === picked) ? picked : "stats";

    return (
        <div id="inspector">
            <div className="insp-head">
                <span className="insp-name">{username}</span>
                {badges}
                <button aria-label="close" type="button" className="insp-close" onClick={onClose}>
                    ×
                </button>
            </div>

            {script && (
                <Tooltip content={script}>
                    <div className="insp-script">{script.replace(/^.*\./, "")}</div>
                </Tooltip>
            )}
            {state && description !== undefined && <div className="insp-desc">{description ?? ""}</div>}

            <div className="insp-tabs">
                {[...CORE_TABS, ...tabs].map((t) => (
                    <button
                        type="button"
                        key={t.key}
                        className={"insp-tab" + (tab === t.key ? " active" : "")}
                        onClick={() => setPicked(t.key)}
                    >
                        {t.label}
                    </button>
                ))}
            </div>

            <div className="insp-body">
                {error && <div className="insp-error">{error}</div>}
                {!state && !error && (status ?? <div className="insp-dim">loading…</div>)}
                {state && tab === "stats" && <StatsTab state={state}>{statsExtra}</StatsTab>}
                {state && tab === "inventory" && (
                    <InventoryTab state={state} defs={itemDefs} control={inventoryControl} />
                )}
                {state && tab === "bank" && (bankNote ?? <BankTab state={state} defs={itemDefs} />)}
                {state && tab === "quests" && <QuestsTab state={state}>{questsExtra}</QuestsTab>}
                {extra?.render()}
            </div>

            {dock}
        </div>
    );
}

function StatsTab({state, children}: {state: BotPanelState; children?: ReactNode}) {
    const skills = useMemo(
        () =>
            SKILL_ORDER.flatMap((name) => {
                const s = entry(state.skills, name);
                return s ? [{key: name.toLowerCase(), level: s.level, maxLevel: s.maxLevel, xp: s.xp}] : [];
            }),
        [state.skills],
    );
    return (
        <div className="insp-stats">
            <StatsPanel skills={skills} questPoints={state.questPoints} combatLevel={combatLevel(state.skills)} />
            {children}
        </div>
    );
}

// The stack an item verb acts on: a bank note carries its item's id.
function stackOf(it: InventoryItem): {id: number; noted: boolean} {
    return {id: it.id, noted: it.noted === true};
}

function sameStack(a: {id: number; noted: boolean}, it: InventoryItem): boolean {
    return a.id === it.id && a.noted === (it.noted === true);
}

type InventoryCell = InventoryItem & PackCell;

function InventoryTab({
    state,
    defs,
    control,
}: {
    state: BotPanelState;
    defs: ItemDefs;
    control: InventoryControl | undefined;
}) {
    const inv = state.inventory;
    const full = useItemDefsFull();
    const [menu, setMenu] = useState<GameMenuAt | null>(null);
    const name = useCallback((id: number) => itemName(defs, id), [defs]);
    const packUsed = state.packSlotsUsed ?? inv.length;
    const offPack = inv.length - packUsed;
    // Where the worn items take no pack slot, they are drawn after the pack's slots rather than among them.
    const [pack, worn] = useMemo(() => {
        const cells = inv.map((it): InventoryCell => ({...it, worn: it.equipped, noted: it.noted === true}));
        return offPack > 0 ? [cells.filter((c) => !c.worn), cells.filter((c) => c.worn)] : [cells, []];
    }, [inv, offPack]);
    const useItem = control?.useItem ?? null;

    const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

    const openMenu = (e: MouseEvent, it: InventoryCell) => {
        e.preventDefault();
        if (!control) return;
        const def = full?.[String(it.id)];
        const label = name(it.id);
        const entries: GameMenuEntry[] = [];
        if (useItem && !sameStack(useItem, it) && !it.equipped) {
            entries.push({
                label: `Use ${useItem.name} with`,
                name: label,
                run: () => {
                    control.act("use_item_on_item", useItem, it.id);
                    control.onUseItemChange(null);
                },
            });
        }
        if (it.equipped) {
            entries.push({label: "Remove", name: label, run: () => control.act("item_unwield", stackOf(it))});
        } else if (def?.wearable && !it.noted) {
            entries.push({
                label: def.wield ? "Wield" : "Wear",
                name: label,
                run: () => control.act("item_wield", stackOf(it)),
            });
        }
        if (def?.command && !it.noted) {
            entries.push({label: cap(def.command), name: label, run: () => control.act("item_command", stackOf(it))});
        }
        entries.push({label: "Use", name: label, run: () => control.onUseItemChange({...stackOf(it), name: label})});
        entries.push({label: "Drop", name: label, run: () => control.act("item_drop", stackOf(it))});
        entries.push({label: "Cancel", name: ""});
        setMenu({x: e.clientX, y: e.clientY, entries});
    };
    const armed = (it: InventoryCell) => (useItem != null && sameStack(useItem, it) ? "slot-armed" : undefined);

    return (
        <div>
            <div className="insp-count">
                {packUsed}/{INVENTORY_SLOTS} slots{offPack > 0 ? ` · ${offPack} worn` : ""}
            </div>
            <InventoryGrid items={pack} defs={full} name={name} cellClass={armed} onContextMenu={openMenu} />
            {worn.length > 0 && (
                <InventoryGrid
                    items={worn}
                    defs={full}
                    slots={0}
                    name={name}
                    cellClass={armed}
                    onContextMenu={openMenu}
                />
            )}
            {menu && <GameMenu menu={menu} onClose={() => setMenu(null)} />}
        </div>
    );
}

function QuestsTab({state, children}: {state: BotPanelState; children?: ReactNode}) {
    const quests = state.quests;
    if (quests.length === 0) return <div className="insp-dim">no quest data</div>;
    const done = quests.filter((q) => questCompleted(q.stage)).length;
    const inProgress = quests.filter((q) => q.stage > 0).length;
    const rank = (s: number) => (questCompleted(s) ? Number.MAX_SAFE_INTEGER : s);
    const rows = [...quests].sort((a, b) => rank(b.stage) - rank(a.stage) || a.name.localeCompare(b.name));
    return (
        <div>
            {children}
            <div className="insp-count">
                {done}/{quests.length} complete{inProgress > 0 ? ` · ${inProgress} in progress` : ""}
                {` · ${state.questPoints} quest point${state.questPoints === 1 ? "" : "s"}`}
            </div>
            <ul className="insp-itemlist">
                {rows.map((q) => {
                    const gang = arravGang(q.id, q.stage);
                    return (
                        <li key={q.id} className="insp-item">
                            <span className="insp-item-name">{q.name}</span>
                            {q.miniquest && <span className="q-badge q-mini">mini</span>}
                            {gang && <span className={"q-badge " + arravGangClass(gang)}>{gang}</span>}
                            <span className={"q-badge " + questStageClass(q.stage)}>
                                {questStageLabel(q.stage, q.stageLabel)}
                            </span>
                        </li>
                    );
                })}
            </ul>
        </div>
    );
}

function BankTab({state, defs}: {state: BotPanelState; defs: ItemDefs}) {
    const full = useItemDefsFull();
    const name = useCallback((id: number) => itemName(defs, id), [defs]);
    let empty = state.status === "ONLINE" ? "bank empty or never opened" : "no cached bank";
    if (state.bankSeen !== undefined) empty = state.bankSeen ? "bank empty" : "bank contents unknown: open a bank";
    return (
        <div className="insp-bank insp-bank-tab">
            <div className="insp-count">
                {state.bank.length}
                {state.bankMaxSize ? `/${state.bankMaxSize}` : ""} slots
            </div>
            <BankGrid bank={state.bank} defs={full} name={name} emptyNote={empty} />
        </div>
    );
}
