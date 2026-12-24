import {STATE_LABEL, type BotRow} from "./logic";
import "./bots.css";

/** A bot's state: its dot and word. */
export function StatePill({row}: {row: Pick<BotRow, "bot">}) {
    const s = row.bot?.state ?? "none";
    return (
        <span className={`bt-state ${s}`}>
            <span className="bt-dot" />
            {STATE_LABEL[s]}
        </span>
    );
}
