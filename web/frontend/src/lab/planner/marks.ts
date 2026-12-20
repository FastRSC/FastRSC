// The route panel's marks on the world view: the trip's ends, and the transports of the route shown, each tile
// outlined on the floor in view, the transports numbered as the panel lists them.

import {boxPerimeter, drapeGate, type OverlayContext, type ViewerOverlay} from "@rsc-map-renderer/world3d";
import type {Ribbon} from "@rsc-map-renderer/world3d/World3DSight.ts";
import type {TagPool} from "@rsc-map-renderer/world3d/World3DTags.ts";
import type {Tile} from "../bots/game/route.ts";

/** A marked tile, y absolute; `label` printed on it, none for "". */
export interface RouteMark {
    at: Tile;
    kind: "from" | "to" | "entry" | "landing";
    label: string;
}

const COLOUR: Record<RouteMark["kind"], number> = {
    from: 0x58ff8a,
    to: 0xf85149,
    entry: 0xffc857,
    landing: 0xffc857,
};

export function routeMarksOverlay(floorRows: number): ViewerOverlay<readonly RouteMark[]> {
    const ribbons = new Map<string, Ribbon>();
    let labels: TagPool | null = null;
    const stale = drapeGate();
    const key = (m: RouteMark) => `${m.kind} ${String(m.at.x)} ${String(m.at.y)}`;
    const shown = (ctx: OverlayContext, m: RouteMark) => Math.floor(m.at.y / floorRows) === ctx.floor;
    return {
        mount(ctx) {
            labels = ctx.tags({
                css: "font:600 11px monospace;color:#fff;text-shadow:0 1px 2px rgba(0,0,0,.9);",
                anchor: "centre",
                interactive: false,
            });
        },
        frame(ctx, marks) {
            if (stale(ctx, marks)) {
                const seen = new Set<string>();
                for (const m of marks) {
                    if (!shown(ctx, m)) continue;
                    const k = key(m);
                    seen.add(k);
                    let ribbon = ribbons.get(k);
                    if (!ribbon) {
                        ribbon = ctx.ribbon({color: COLOUR[m.kind], opacity: 0.95, ghostOpacity: 0.35});
                        ribbons.set(k, ribbon);
                    }
                    const box = {x0: m.at.x, z0: m.at.y, x1: m.at.x, z1: m.at.y};
                    ribbon.extrude([{pts: boxPerimeter(box), closed: true}], ctx.toWorld);
                }
                for (const [k, ribbon] of ribbons)
                    if (!seen.has(k)) {
                        ribbon.dispose();
                        ribbons.delete(k);
                    }
            }
            labels?.begin(ctx.view, ctx.camera);
            for (const m of marks)
                if (m.label !== "" && shown(ctx, m)) labels?.put(key(m), ctx.toWorld(m.at.x, m.at.y), m.label);
            labels?.end();
            return undefined;
        },
    };
}
