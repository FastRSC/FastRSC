import type {BankMove, BankSlot, DuelMove, InventoryItem, ItemDefs, OpenWindows, TradeMove} from "./api";
import {BankWindow} from "./BankWindow";
import {ExchangeWindow} from "./ExchangeWindow";
import {OptionMenu} from "./OptionMenu";
import {ShopWindow} from "./ShopWindow";

// The most stacks a trade offer, and a duel's stake, may hold:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/PlayerTradeHandler.java#L248
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/PlayerDuelHandler.java#L340
const TRADE_STACKS = 12;
const DUEL_STACKS = 8;

export interface BotWindowsProps {
    windows: OpenWindows;
    pack: readonly InventoryItem[];
    /** The bank's slots and capacity, as last seen; null when not known. */
    bank: readonly BankSlot[] | null;
    bankCapacity: number | null;
    defs: ItemDefs;
    /** Each makes a move; it rejects when the move was not made. Without one, its window is only shown. */
    onBank?: (move: BankMove) => Promise<void>;
    onTrade?: (move: TradeMove) => Promise<void>;
    onDuel?: (move: DuelMove) => Promise<void>;
}

// A move whose failure the page shows by itself.
function fire(move: Promise<void>): void {
    move.catch(() => undefined);
}

/** The bot's open screens: its bank, shop, trade or duel, with the moves its buttons make, and the dialogue's options. */
export function BotWindows(props: BotWindowsProps) {
    const menu = props.windows.menu;
    return (
        <>
            <Screen {...props} />
            {menu && menu.length > 0 && <OptionMenu options={menu} />}
        </>
    );
}

function Screen(props: BotWindowsProps) {
    const {windows, pack, defs, onBank, onTrade, onDuel} = props;
    if (windows.bank) {
        return (
            <BankWindow
                bank={props.bank ?? []}
                capacity={props.bankCapacity}
                pack={pack}
                defs={defs}
                screen={windows.bank}
                onMove={onBank && ((move) => fire(onBank(move)))}
            />
        );
    }
    if (windows.shop) return <ShopWindow screen={windows.shop} pack={pack} defs={defs} />;
    if (windows.trade) {
        const t = windows.trade;
        return (
            <ExchangeWindow
                kind="trade"
                partner={t.partner}
                mine={t.mine}
                theirs={t.theirs}
                accepted={t.accepted}
                theyAccepted={t.theyAccepted}
                confirm={t.confirm}
                pack={pack}
                defs={defs}
                maxStacks={TRADE_STACKS}
                moves={
                    onTrade && {
                        onOffer: (items) => onTrade({action: "offer", items}),
                        onAccept: () => fire(onTrade({action: "accept"})),
                        onConfirm: () => onTrade({action: "confirm"}),
                        onDecline: () => fire(onTrade({action: "decline"})),
                    }
                }
            />
        );
    }
    if (windows.duel) {
        const d = windows.duel;
        return (
            <ExchangeWindow
                kind="duel"
                partner={d.opponent}
                mine={d.mine}
                theirs={d.theirs}
                accepted={d.accepted}
                theyAccepted={d.theyAccepted}
                confirm={d.confirm}
                rules={{noRetreat: d.noRetreat, noMagic: d.noMagic, noPrayer: d.noPrayer, noWeapons: d.noWeapons}}
                pack={pack}
                defs={defs}
                maxStacks={DUEL_STACKS}
                moves={
                    onDuel && {
                        onOffer: (items) => onDuel({action: "offer", items}),
                        onRules: (rules) => onDuel({action: "rules", rules}),
                        onAccept: () => fire(onDuel({action: "accept"})),
                        onConfirm: () => onDuel({action: "confirm"}),
                        onDecline: () => fire(onDuel({action: "decline"})),
                    }
                }
            />
        );
    }
    return null;
}
