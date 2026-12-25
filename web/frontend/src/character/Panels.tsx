import {memo, type MouseEvent, type ReactNode, useCallback, useMemo, useState} from "react";
import {BankGrid} from "@rsc-map-renderer/livemap/BankGrid.tsx";
import {EquipmentDoll} from "@rsc-map-renderer/livemap/EquipmentDoll.tsx";
import {InventoryGrid, type ItemFacts, type PackCell} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {PanelTabIcon} from "@rsc-map-renderer/livemap/PanelTabIcon.tsx";
import type {StatsSkill} from "@rsc-map-renderer/livemap/StatsPanel.tsx";
import {Tooltip} from "@rsc-map-renderer/world3d/ui/Tooltip.tsx";
import {WORN_SLOTS, type WornSlot} from "@rsc-map-renderer/world3d/wornSlots.ts";
import {skillNames} from "../home/logic";
import {wornItems} from "../itemFacts";
import type {Box} from "../staff/api";
import type {Traits} from "./traits";
import type {ItemRule, Rules, Shown} from "./draft";
import type {EditCell, EditPowers, Editor} from "./Edits";
import {bankCellAt, DollEdit, GridEdit, packCellAt, StatsEdit} from "./InPlace";

// The panels the staff character page and the bot lab share: the game's stats, inventory, equipment and bank of a
// character, each editable in place.

/** `Player.MAX_FATIGUE`, which the client shows as 100% (Player.java:109). */
export const MAX_FATIGUE = 150000;

/** The fatigue as the client shows it, in whole per cent. */
export const fatiguePercent = (fatigue: number) =>
    Math.floor((Math.min(Math.max(fatigue, 0), MAX_FATIGUE) * 100) / MAX_FATIGUE);

/** The panels in their editing mode: what the viewer may edit, the editor, and whether the character is online. */
export interface Editing {
    powers: EditPowers;
    editor: Editor;
    online: boolean;
}

/** A fact of the character's: its label over its value. */
export function Fact({label, children}: {label: string; children: ReactNode}) {
    return (
        <div>
            <small>{label}</small>
            <b>{children}</b>
        </div>
    );
}

export type PanelTab = "stats" | "inventory" | "equipment" | "bank";
const PANELS: {key: PanelTab; label: string}[] = [
    {key: "stats", label: "Stats"},
    {key: "inventory", label: "Inventory"},
    {key: "equipment", label: "Equipment"},
    {key: "bank", label: "Bank"},
];

/** A tab past the game's panels: its label and what it shows. */
export interface PanelMore {
    key: string;
    label: string;
    body: ReactNode;
}

const NO_MORE: readonly PanelMore[] = [];
const NO_ICONS: Readonly<Record<string, ReactNode>> = {};

const NO_ITEM: ItemRule = {stackable: false, slot: null, blocks: []};

/** The realm's rules a draft reads: its items' stacking and slots, and whether worn items go to an equipment tab. */
export function draftRules(facts: ItemFacts | undefined, equipmentTab: boolean): Rules {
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

/**
 * The game's own panels of the character, as `view` shows it and as its realm (`traits`) has them: the equipment tab
 * only where `equipment`, then `more`'s tabs. A tab with an icon in `tabIcons`, by its key, shows only that, as the
 * game's tabs do, named in a tip.
 */
export function Panels({
    view,
    questPoints,
    facts,
    combatLevel,
    traits,
    edit,
    equipment = true,
    more = NO_MORE,
    tabIcons = NO_ICONS,
}: {
    view: Shown;
    questPoints: number;
    facts: ItemFacts | undefined;
    combatLevel: number;
    traits: Traits;
    edit: Editing | null;
    equipment?: boolean;
    more?: readonly PanelMore[];
    tabIcons?: Readonly<Record<string, ReactNode>>;
}) {
    const [picked, setPicked] = useState<string>("stats");
    const tab = picked === "equipment" && !equipment ? "inventory" : picked;
    // Each part drawn from the part of `view` it shows, so a part that did not change is not drawn again.
    const {skills: viewSkills, inventory: viewInventory, bank: viewBank, equipment: viewEquipment} = view;
    const names = useMemo(() => skillNames(viewSkills.length), [viewSkills]);
    const skills = useMemo<StatsSkill[]>(
        () =>
            viewSkills.map((k, i) => ({
                key: names[i] ?? `skill${i}`,
                level: k.current,
                maxLevel: k.max,
                xp: k.experience,
            })),
        [viewSkills, names],
    );
    const fatigue = view.fatigue;
    const inventory = useMemo<PackCell[]>(
        () => viewInventory.map((h) => ({id: h.item, amount: h.amount, worn: h.worn, noted: h.noted})),
        [viewInventory],
    );
    const bank = useMemo(() => viewBank.map((h, slot) => ({slot, id: h.item, amount: h.amount})), [viewBank]);
    const worn = useMemo(
        () =>
            wornItems(
                [...inventory.filter((c) => c.worn), ...viewEquipment.map((e) => ({id: e.item, amount: e.amount}))],
                facts,
            ),
        [inventory, viewEquipment, facts],
    );
    const itemName = useCallback((id: number) => facts?.[String(id)]?.name ?? "Item", [facts]);
    const packCells = useMemo<EditCell[]>(
        () => inventory.map((c, slot) => ({slot, item: c.id, amount: c.amount, noted: c.noted, worn: c.worn})),
        [inventory],
    );
    const wornCells = useMemo<EditCell[]>(
        () => viewEquipment.map((e) => ({slot: e.slot, item: e.item, amount: e.amount, noted: e.noted})),
        [viewEquipment],
    );
    // What the doll's slot shows, as `worn` puts it there: the last worn stack whose item names the slot.
    const wornAt = useCallback(
        (slot: WornSlot): {box: Box; cell: EditCell} | null => {
            const all: {box: Box; cell: EditCell}[] = [
                ...packCells.filter((_, i) => inventory[i]?.worn).map((cell) => ({box: "inventory" as const, cell})),
                ...wornCells.map((cell) => ({box: "equipment" as const, cell})),
            ];
            return all.filter((w) => facts?.[String(w.cell.item)]?.slot === slot).at(-1) ?? null;
        },
        [packCells, wornCells, inventory, facts],
    );
    const packAt = useMemo(() => packCellAt(packCells), [packCells]);
    const bankAt = useMemo(() => bankCellAt(bank), [bank]);
    const packGrid = useCallback(
        (open: ((e: MouseEvent<HTMLElement>) => void) | undefined) => (
            <InventoryGrid items={inventory} defs={facts} name={itemName} onClick={open} />
        ),
        [inventory, facts, itemName],
    );
    const doll = useCallback(
        (open: ((e: MouseEvent<HTMLElement>, slot: WornSlot) => void) | undefined) => (
            <EquipmentDoll worn={worn} defs={facts} onClick={open} />
        ),
        [worn, facts],
    );
    const bankGrid = useCallback(
        (open: ((e: MouseEvent<HTMLElement>) => void) | undefined) => (
            <BankGrid bank={bank} defs={facts} name={itemName} onClick={open} />
        ),
        [bank, facts, itemName],
    );
    const items = edit?.powers.items === true;
    const spawn = edit?.powers.spawn === true;
    return (
        <section className="card st-card st-panels">
            <MemoPanelTabs tab={tab} equipment={equipment} more={more} tabIcons={tabIcons} onPick={setPicked} />
            <div className="cd-panes st-panes">
                <section className={"cd-pane" + (tab === "stats" ? " on" : "")} aria-label="Stats">
                    <h3 className="cd-pane-title">Stats</h3>
                    <StatsEdit
                        skills={skills}
                        names={names}
                        questPoints={traits.openpkPoints ? null : questPoints}
                        fatiguePercent={traits.fatigue ? fatiguePercent(fatigue) : null}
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
                        cellAt={packAt}
                        spawn={spawn}
                        facts={facts}
                        online={edit?.online === true}
                        editor={items ? edit.editor : null}
                        force={edit?.powers.forceEquip === true}
                    >
                        {packGrid}
                    </GridEdit>
                </section>
                {equipment && (
                    <section
                        className={"cd-pane cd-equipment" + (tab === "equipment" ? " on" : "")}
                        aria-label="Equipment"
                    >
                        <h3 className="cd-pane-title">Equipment</h3>
                        <DollEdit
                            wornAt={wornAt}
                            facts={facts}
                            online={edit?.online === true}
                            editor={items ? edit.editor : null}
                            force={edit?.powers.forceEquip === true}
                        >
                            {doll}
                        </DollEdit>
                    </section>
                )}
                <section className={"cd-pane insp-bank" + (tab === "bank" ? " on" : "")} aria-label="Bank">
                    <h3 className="cd-pane-title">Bank</h3>
                    <GridEdit
                        box="bank"
                        cellAt={bankAt}
                        spawn={spawn}
                        facts={facts}
                        online={edit?.online === true}
                        editor={items ? edit.editor : null}
                    >
                        {bankGrid}
                    </GridEdit>
                </section>
                {more.map((t) => (
                    <section
                        key={t.key}
                        className={"cd-pane cd-more" + (tab === t.key ? " on" : "")}
                        aria-label={t.label}
                    >
                        <h3 className="cd-pane-title">{t.label}</h3>
                        {t.body}
                    </section>
                ))}
            </div>
        </section>
    );
}

/**
 * The game's panels as tabs, then any `more`: a tab with an icon in `tabIcons` shows only that, named in a tip. The
 * character pages', a bot's and staff's.
 */
export function PanelTabs<K extends string = never>({
    tab,
    equipment = true,
    more = NO_TABS,
    tabIcons = NO_ICONS,
    onPick,
}: {
    tab: PanelTab | NoInfer<K>;
    equipment?: boolean;
    more?: readonly {key: K; label: string}[];
    tabIcons?: Readonly<Record<string, ReactNode>>;
    onPick: (key: PanelTab | NoInfer<K>) => void;
}) {
    return (
        <div className="cd-tabs" role="tablist" aria-label="Panels">
            {[
                ...PANELS.filter((t) => equipment || t.key !== "equipment").map((t) => ({
                    ...t,
                    plain: <PanelTabIcon kind={t.key} box={18} />,
                })),
                ...more.map((t) => ({key: t.key, label: t.label, plain: null})),
            ].map((t) => {
                const icon = Object.hasOwn(tabIcons, t.key) ? tabIcons[t.key] : undefined;
                return (
                    <Tooltip key={t.key} content={icon === undefined ? null : t.label}>
                        <button
                            type="button"
                            role="tab"
                            aria-selected={tab === t.key}
                            className={
                                "cd-tab" + (icon === undefined ? "" : " cd-tab-icon") + (tab === t.key ? " on" : "")
                            }
                            onClick={() => onPick(t.key)}
                        >
                            {icon ?? t.plain}
                            {icon === undefined && t.plain === null ? (
                                t.label
                            ) : (
                                <span className="cd-tab-label">{t.label}</span>
                            )}
                        </button>
                    </Tooltip>
                );
            })}
        </div>
    );
}
const MemoPanelTabs = memo(PanelTabs<string>);
const NO_TABS: readonly never[] = [];
