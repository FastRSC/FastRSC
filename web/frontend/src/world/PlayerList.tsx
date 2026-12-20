import {memo, useState} from "react";
import {type MapEntity, VirtualRows} from "@rsc-map-renderer/livemap";

function rowHeight(): number {
    if (typeof getComputedStyle !== "function") return 32;
    const px = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ov-row-h"));
    return Number.isFinite(px) && px > 0 ? px : 32;
}

/**
 * The Players panel's rows, a row a player, of which only the ones in view are drawn; drawn again only when what they
 * show changes, not with every change of the page around them.
 */
export const PlayerList = memo(function PlayerList({
    players,
    current,
    onPeek,
    onPick,
}: {
    players: readonly MapEntity[];
    /** The player the camera follows, by its key; null for none. */
    current: number | null;
    /** Told of the player the pointer comes to or presses, ahead of a click. */
    onPeek: (key: number) => void;
    onPick: (p: MapEntity) => void;
}) {
    const [height] = useState(rowHeight);
    return (
        <VirtualRows
            className="player-rows"
            count={players.length}
            rowHeight={height}
            rowKey={(i) => players[i].serverIndex}
            renderRow={(i) => {
                const p = players[i];
                return (
                    <button
                        type="button"
                        className={"list-row" + (p.serverIndex === current ? " current" : "")}
                        onPointerEnter={() => onPeek(p.serverIndex)}
                        onPointerDown={() => onPeek(p.serverIndex)}
                        onClick={() => onPick(p)}
                    >
                        <span className="grow">{p.name}</span>
                        <span className="meta">
                            {p.combatLvl != null ? `lvl ${p.combatLvl} · ` : ""}
                            {p.x}, {p.z}
                        </span>
                    </button>
                );
            }}
        />
    );
});
