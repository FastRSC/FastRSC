import type {World} from "../home/api";
import {num} from "../home/numbers";
import {Sk, skRows} from "../home/Skeleton";

/** Each world, as the site's world list has it (`/api/worlds`): live with its players, or down; a few still to come. */
export function WorldsStrip({worlds}: {worlds: readonly World[] | null}) {
    return (
        <div className="st-worlds" aria-label="Worlds">
            {worlds == null &&
                skRows(3).map((i) => (
                    <span key={i} className="chip st-world" aria-hidden>
                        <Sk w={44} />
                    </span>
                ))}
            {(worlds ?? []).map((w) => (
                <span
                    key={w.world}
                    className={"chip st-world" + (w.live ? "" : " down")}
                    data-world={w.world}
                    aria-label={`World ${w.world} ${w.live ? "up" : "down"}`}
                >
                    <span className={"dot" + (w.live ? "" : " off")} />
                    <b className="num">{w.world}</b>
                    <span className="num muted">{w.live && w.players != null ? num(w.players) : "—"}</span>
                </span>
            ))}
        </div>
    );
}
