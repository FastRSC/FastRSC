import {CircleMarker, Rectangle} from "react-leaflet";
import {type Footprint, focusOfKey, type MapEntity, type NpcSpawnInfo, resolveNpc} from "@rsc-map-renderer/world3d";

const RING = {color: "#ffd76a", weight: 3, fill: false, interactive: false} as const;
const BOX = {color: "#ffd76a", weight: 2, fill: false, interactive: false} as const;

/**
 * The selection's ring on the 2D map, round the selected NPC (`npc:<index>`) where it is now, its ghost at its spawn
 * while it is not in the world, or round the selected player (`pl:<index>`); or a box round the selected scenery
 * object's whole footprint, `foot`. Nothing on another floor or without one.
 */
export function SelectionRing2D({
    selectedKey,
    foot,
    npcs,
    players,
    spawnIndex,
    width,
    floorHeight,
    floor,
}: {
    selectedKey: string | null;
    foot: Footprint | null;
    npcs: readonly MapEntity[];
    players: readonly MapEntity[];
    spawnIndex: ReadonlyMap<number, NpcSpawnInfo>;
    width: number;
    floorHeight: number;
    floor: number;
}) {
    if (foot) {
        if (Math.floor(foot.z0 / floorHeight) !== floor) return null;
        const base = floor * floorHeight;
        // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1].
        return (
            <Rectangle
                bounds={[
                    [foot.z0 - base, width - foot.x1 - 1],
                    [foot.z1 - base + 1, width - foot.x0],
                ]}
                pathOptions={BOX}
            />
        );
    }
    if (!selectedKey) return null;
    const focus = focusOfKey(selectedKey);
    const index = Number(selectedKey.split(":")[1]);
    const at = focus
        ? resolveNpc(focus, npcs, spawnIndex)
        : selectedKey.startsWith("pl:")
          ? (players.find((p) => p.serverIndex === index) ?? null)
          : null;
    if (!at || Math.floor(at.z / floorHeight) !== floor) return null;
    // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1].
    const z = at.z - floor * floorHeight;
    return <CircleMarker center={[z + 0.5, width - at.x - 0.5]} radius={11} pathOptions={RING} />;
}
