import {type MouseEvent, useMemo, useState} from "react";
import {type ItemAtlasIndex, Tooltip} from "@rsc-map-renderer/world3d";
import type {BankMove, BankPreset, BankScreen, BankSlot, InventoryItem, ItemDefs} from "./api";
import {compact, thousands} from "./format";
import {GameMenu, type GameMenuAt, type GameMenuEntry} from "./GameMenu";
import {
    AmountPicker,
    type CarriedStack,
    ItemSlot,
    SlotTips,
    type SlotDrag,
    useCarried,
    useItemAtlas,
    useItemDefsFull,
    useSlotAmount,
} from "./ItemSlots";
import {BankFind, bankShown, bankWorth, priceOf, type Rearrange, useKept} from "./BankGrid";
import "./windows.css";

const nameOf = (defs: ItemDefs, id: number) => defs[String(id)] ?? `item ${id}`;

// A dragged stack's bank slot and item, under a type of the window's own, so nothing else dropped on a slot is taken
// for one.
const DRAGGED_STACK = "application/x-bank-stack";

// The counts the game's bank menu offers, then the one typed below when it is none of them.
const MENU_AMOUNTS = [1, 5, 10, 50];

export interface BankWindowProps {
    screen: BankScreen;
    bank: readonly BankSlot[];
    /** The bank's slots; null when not known. */
    capacity: number | null;
    pack: readonly InventoryItem[];
    defs: ItemDefs;
    /** Makes a move; without it the bank is only shown, searched and sorted. */
    onMove?: (move: BankMove) => void;
}

/**
 * The bot's open bank. A click on a banked stack withdraws, one on a carried stack deposits, as many as the amount
 * chosen below, and a right click offers the game's own counts; a worn item goes straight in where the world takes it
 * so. The bank is searched and sorted here, and where the world lets it, rearranged by dragging a stack onto another.
 */
export function BankWindow({screen, bank, capacity, pack, defs, onMove}: BankWindowProps) {
    return onMove ? (
        <Bank screen={screen} bank={bank} capacity={capacity} pack={pack} defs={defs} onMove={onMove} />
    ) : (
        <BankShown screen={screen} bank={bank} capacity={capacity} pack={pack} defs={defs} />
    );
}

/** The bank as it is: its stacks and the pack's, searched and sorted, with no move. */
function BankShown({bank, capacity, pack, defs}: Omit<BankWindowProps, "onMove">) {
    const atlas = useItemAtlas();
    const defsFull = useItemDefsFull();
    const carried = useCarried(pack);
    const [sort, setSort] = useKept("sort");
    const [filter, setFilter] = useState("");
    const name = (id: number) => nameOf(defs, id);
    const wealth = useMemo(() => bankWorth(bank, defsFull), [bank, defsFull]);
    const shown = useMemo(
        () => bankShown(bank, (id) => nameOf(defs, id), defsFull, filter, sort),
        [bank, defs, defsFull, filter, sort],
    );
    return (
        <div className="item-window bank-window" role="dialog" aria-label="bank">
            <div className="item-window-head">
                <span className="item-window-title">Bank</span>
                <span className="item-window-meta">
                    {bank.length}
                    {capacity ? `/${capacity}` : ""}
                </span>
                {wealth > 0 && (
                    <Tooltip content={`${thousands(wealth)} gp`}>
                        <span className="item-window-meta">{compact(wealth)} gp</span>
                    </Tooltip>
                )}
            </div>
            <div className="bank-tools">
                <BankFind filter={filter} onFilter={setFilter} sort={sort} onSort={setSort} found={shown.length} />
            </div>
            <div className="slot-grid bank-grid-bank">
                {shown.map((s) => (
                    <ItemSlot
                        key={s.slot}
                        atlas={atlas}
                        id={s.id}
                        name={name(s.id)}
                        count={s.amount}
                        banked
                        tip={`${name(s.id)} (${thousands(s.amount)} banked, ${thousands(priceOf(defsFull, s.id) * s.amount)} gp)`}
                    />
                ))}
                <SlotTips />
                {shown.length === 0 && <div className="slot-empty">{bank.length === 0 ? "empty" : "no match"}</div>}
            </div>
            <div className="slot-grid slot-grid-pack">
                {carried.map((it) => (
                    <ItemSlot
                        key={it.key}
                        atlas={atlas}
                        id={it.id}
                        name={name(it.id)}
                        count={it.count > 1 ? it.count : undefined}
                        worn={it.worn}
                        noted={it.noted}
                        tip={`${name(it.id)} (${thousands(it.count)} ${it.worn ? "worn" : it.noted ? "noted" : "carried"})`}
                    />
                ))}
                <SlotTips />
            </div>
        </div>
    );
}

function Bank({screen, bank, capacity, pack, defs, onMove}: BankWindowProps & {onMove: (move: BankMove) => void}) {
    const atlas = useItemAtlas();
    const defsFull = useItemDefsFull();
    const carried = useCarried(pack);
    const {amount, setAmount, take} = useSlotAmount();
    const [noted, setNoted] = useKept("noted");
    const [sort, setSort] = useKept("sort");
    const [rearrange, setRearrange] = useKept("rearrange");
    const [filter, setFilter] = useState("");
    const [menu, setMenu] = useState<GameMenuAt | null>(null);
    const [dragged, setDragged] = useState<number | null>(null);
    const [over, setOver] = useState<number | null>(null);

    const name = (id: number) => nameOf(defs, id);
    // The game's own total: every banked stack at its item's base price, but for those that cannot be traded.
    const wealth = useMemo(() => bankWorth(bank, defsFull), [bank, defsFull]);
    const shown = useMemo(
        () => bankShown(bank, (id) => nameOf(defs, id), defsFull, filter, sort),
        [bank, defs, defsFull, filter, sort],
    );

    const amountLabel = amount === "all" ? "all" : String(amount);
    const counts =
        typeof amount === "number" && !MENU_AMOUNTS.includes(amount) ? [...MENU_AMOUNTS, amount] : MENU_AMOUNTS;
    const asNotes = screen.notes && noted;
    const withdraw = (id: number, n: number) => {
        if (n > 0) onMove({action: "withdraw", item: id, amount: n, noted: asNotes});
    };
    const deposit = (id: number, n: number) => {
        if (n > 0) onMove({action: "deposit", item: id, amount: n});
    };
    const unequip = (id: number) => onMove({action: "unequip", item: id});

    const loose = carried.filter((it) => !it.worn);
    const worn = carried.filter((it) => it.worn);
    const depositPack = () => {
        if (screen.depositAll) {
            onMove({action: "deposit_inventory"});
            return;
        }
        // A deposit counts the item's noted and unnoted stacks alike and takes from its last one, worn or not, so each
        // item is deposited once, all of it, and none that is also worn:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Bank.java#L539-L549
        const wornIds = new Set(worn.map((it) => it.id));
        const byId = new Map<number, number>();
        for (const it of loose) {
            if (!wornIds.has(it.id)) byId.set(it.id, (byId.get(it.id) ?? 0) + it.count);
        }
        for (const [id, n] of byId) deposit(id, n);
    };

    const openMenu = (e: MouseEvent, entries: GameMenuEntry[]) => {
        e.preventDefault();
        setMenu({x: e.clientX, y: e.clientY, entries});
    };
    const withdrawMenu = (s: BankSlot): GameMenuEntry[] => {
        const item = name(s.id);
        const out: GameMenuEntry[] = counts.map((n) => ({
            label: `Withdraw-${n}`,
            name: item,
            run: () => withdraw(s.id, Math.min(n, s.amount)),
        }));
        out.push({label: "Withdraw-All", name: item, run: () => withdraw(s.id, s.amount)});
        if (s.amount > 1) {
            out.push({label: "Withdraw-All-But-1", name: item, run: () => withdraw(s.id, s.amount - 1)});
        }
        return out;
    };
    const depositMenu = (it: CarriedStack): GameMenuEntry[] => {
        const item = name(it.id);
        return [
            ...counts.map((n) => ({
                label: `Deposit-${n}`,
                name: item,
                run: () => deposit(it.id, Math.min(n, it.count)),
            })),
            {label: "Deposit-All", name: item, run: () => deposit(it.id, it.count)},
        ];
    };

    // As the game's client, only in the bank's own order and without a search, so a stack lands where it is seen to.
    const searching = filter.trim() !== "";
    const dragMode = screen.rearrange && sort === "bank" && !searching && rearrange !== "none" ? rearrange : null;
    const endDrag = () => {
        setDragged(null);
        setOver(null);
    };
    const drag = (s: BankSlot): SlotDrag | undefined =>
        dragMode === null
            ? undefined
            : {
                  draggable: true,
                  onDragStart: (e) => {
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData(DRAGGED_STACK, `${s.slot}:${s.id}`);
                      setDragged(s.slot);
                  },
                  onDragOver: (e) => {
                      if (!e.dataTransfer.types.includes(DRAGGED_STACK)) return;
                      e.preventDefault();
                      setOver(s.slot);
                  },
                  onDragLeave: () => setOver((o) => (o === s.slot ? null : o)),
                  onDrop: (e) => {
                      e.preventDefault();
                      const [from, id] = e.dataTransfer.getData(DRAGGED_STACK).split(":").map(Number);
                      // The stack picked up, only while it is still where it was: the bank may have changed meanwhile.
                      if (from !== s.slot && bank.some((b) => b.slot === from && b.id === id)) {
                          onMove({action: dragMode, slot: from, to: s.slot});
                      }
                      endDrag();
                  },
                  onDragEnd: endDrag,
              };

    const packSlot = (it: CarriedStack) => {
        const count = it.count > 1 ? it.count : undefined;
        if (it.worn && screen.unequip) {
            return (
                <ItemSlot
                    key={it.key}
                    atlas={atlas}
                    id={it.id}
                    name={name(it.id)}
                    count={count}
                    worn
                    tip={`Unequip ${name(it.id)} to the bank`}
                    onClick={() => unequip(it.id)}
                    onContextMenu={(e) =>
                        openMenu(e, [{label: "Unequip to bank", name: name(it.id), run: () => unequip(it.id)}])
                    }
                />
            );
        }
        if (it.worn && !screen.wornDeposits) {
            return (
                <ItemSlot
                    key={it.key}
                    atlas={atlas}
                    id={it.id}
                    name={name(it.id)}
                    worn
                    off
                    tip={`${name(it.id)} (worn: take it off first)`}
                />
            );
        }
        return (
            <ItemSlot
                key={it.key}
                atlas={atlas}
                id={it.id}
                name={name(it.id)}
                count={count}
                worn={it.worn}
                noted={it.noted}
                tip={`Deposit ${amountLabel} ${name(it.id)} (${thousands(it.count)} ${it.worn ? "worn" : it.noted ? "noted" : "carried"})`}
                onClick={() => deposit(it.id, take(it.count))}
                onContextMenu={(e) => openMenu(e, depositMenu(it))}
            />
        );
    };

    return (
        <div className="item-window bank-window" role="dialog" aria-label="bank">
            <div className="item-window-head">
                <span className="item-window-title">Bank</span>
                <span className="item-window-meta">
                    {bank.length}
                    {capacity ? `/${capacity}` : ""}
                </span>
                {wealth > 0 && (
                    <Tooltip content={`${thousands(wealth)} gp`}>
                        <span className="item-window-meta">{compact(wealth)} gp</span>
                    </Tooltip>
                )}
                <button
                    aria-label="close"
                    type="button"
                    className="item-window-close"
                    onClick={() => onMove({action: "close"})}
                >
                    ×
                </button>
            </div>
            <div className="bank-tools">
                <BankFind filter={filter} onFilter={setFilter} sort={sort} onSort={setSort} found={shown.length} />
                {screen.rearrange && (
                    <select
                        value={rearrange}
                        disabled={sort !== "bank" || searching}
                        onChange={(e) => setRearrange(e.target.value as Rearrange)}
                    >
                        <option value="none">drag: off</option>
                        <option value="swap">drag: swap</option>
                        <option value="insert">drag: insert</option>
                    </select>
                )}
            </div>
            <div className="slot-grid bank-grid-bank">
                {shown.map((s) => (
                    <ItemSlot
                        key={s.slot}
                        atlas={atlas}
                        id={s.id}
                        name={name(s.id)}
                        count={s.amount}
                        banked
                        className={s.slot === dragged ? "slot-dragged" : s.slot === over ? "slot-drop" : undefined}
                        tip={`Withdraw ${amountLabel} ${name(s.id)}${asNotes ? " as notes" : ""} (${thousands(s.amount)} banked, ${thousands(priceOf(defsFull, s.id) * s.amount)} gp)`}
                        onClick={() => withdraw(s.id, take(s.amount))}
                        onContextMenu={(e) => openMenu(e, withdrawMenu(s))}
                        drag={drag(s)}
                    />
                ))}
                <SlotTips />
                {shown.length === 0 && <div className="slot-empty">{bank.length === 0 ? "empty" : "no match"}</div>}
            </div>
            <div className="bank-tools bank-pack-tools">
                <button type="button" disabled={loose.length === 0} onClick={depositPack}>
                    deposit pack
                </button>
                {screen.depositWorn && (
                    <button type="button" disabled={worn.length === 0} onClick={() => onMove({action: "deposit_worn"})}>
                        deposit worn
                    </button>
                )}
                {screen.presets && <Presets presets={screen.presets} atlas={atlas} name={name} onMove={onMove} />}
            </div>
            <div className="slot-grid slot-grid-pack">
                {carried.map(packSlot)}
                <SlotTips />
            </div>
            <div className="item-window-foot">
                <AmountPicker amount={amount} onChange={setAmount} />
                {screen.notes && (
                    <span className="bank-as">
                        as
                        <button type="button" className={noted ? "" : "active"} onClick={() => setNoted(false)}>
                            items
                        </button>
                        <button type="button" className={noted ? "active" : ""} onClick={() => setNoted(true)}>
                            notes
                        </button>
                    </span>
                )}
            </div>
            {menu && <GameMenu menu={menu} onClose={() => setMenu(null)} />}
        </div>
    );
}

/**
 * The bank's presets: a click loads one; "save" first, and the next click saves what is carried and worn as that one.
 * Pointing at one shows what it holds.
 */
function Presets(props: {
    presets: readonly BankPreset[];
    atlas: ItemAtlasIndex | null;
    name: (id: number) => string;
    onMove: (move: BankMove) => void;
}) {
    const {presets, atlas, name, onMove} = props;
    const [saving, setSaving] = useState(false);
    return (
        <div className="bank-presets">
            <span className="item-window-meta">{saving ? "save as" : "preset"}</span>
            {presets.map((p) => (
                <Tooltip
                    key={p.slot}
                    wide
                    content={<PresetPeek preset={p} saving={saving} atlas={atlas} name={name} />}
                >
                    <button
                        type="button"
                        className={saving ? "bank-preset-saving" : ""}
                        onClick={() => {
                            onMove({action: saving ? "save_preset" : "load_preset", slot: p.slot});
                            setSaving(false);
                        }}
                    >
                        {p.slot + 1}
                    </button>
                </Tooltip>
            ))}
            <button type="button" className={saving ? "active" : ""} onClick={() => setSaving(!saving)}>
                {saving ? "cancel" : "save"}
            </button>
        </div>
    );
}

// What a preset holds, worn first. Loading one never saved banks everything carried and worn:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/BankPreset.java#L97-L175
function PresetPeek({
    preset,
    saving,
    atlas,
    name,
}: {
    preset: BankPreset;
    saving: boolean;
    atlas: ItemAtlasIndex | null;
    name: (id: number) => string;
}) {
    const stacks = [...preset.worn.map((s) => ({...s, worn: true})), ...preset.pack.map((s) => ({...s, worn: false}))];
    return (
        <div className="bank-preset-peek">
            <div>
                {saving ? "save" : "load"} preset {preset.slot + 1}
                {!preset.known ? ": not seen yet" : stacks.length === 0 ? ": empty, loading it banks everything" : ""}
            </div>
            {stacks.length > 0 && (
                <div className="slot-grid">
                    {stacks.map((s, i) => (
                        <ItemSlot
                            key={i}
                            atlas={atlas}
                            id={s.id}
                            name={name(s.id)}
                            count={s.amount > 1 ? s.amount : undefined}
                            worn={s.worn}
                            noted={s.noted}
                            tip={name(s.id)}
                        />
                    ))}
                    <SlotTips />
                </div>
            )}
        </div>
    );
}
