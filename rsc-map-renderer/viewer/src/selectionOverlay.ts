import {boxPerimeter, drapeGate} from "./World3DOverlays";
import type {OverlayContext, ViewerOverlay} from "./World3DOverlays";
import type {Ribbon} from "./World3DSight";
import type {Footprint} from "./footprint";
import {FLOOR_TILES} from "./search/worldSearch";

/** The selected scenery object's outline round its whole footprint (absolute z), on the floor it is on; null, none. */
export function selectionOverlay(): ViewerOverlay<Footprint | null> {
    let ribbon: Ribbon | null = null;
    const stale = drapeGate();
    return {
        mount(ctx: OverlayContext) {
            ribbon = ctx.ribbon({color: 0xffd76a, opacity: 1, ghostOpacity: 0.5, band: "aboveGround"});
        },
        frame(ctx: OverlayContext, foot: Footprint | null) {
            if (!stale(ctx, foot)) return;
            const on = foot != null && Math.floor(foot.z0 / FLOOR_TILES) === ctx.floor;
            ribbon?.extrude(on ? [{pts: boxPerimeter(foot), closed: true}] : [], ctx.toWorld);
        },
    };
}
