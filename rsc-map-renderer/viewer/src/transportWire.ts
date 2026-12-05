import type {TransportKind, TransportPlace} from "./transportPlaces";

/** The bake's transports file: kinds and texts by index, and each place's row with its routes. */
export interface TransportsWire {
    kinds: string[];
    text: string[];
    places: [
        number,
        number,
        number,
        number,
        number,
        number,
        number,
        [number, number, number, number, number, number?, number?][],
    ][];
}

const FLOOR_TILES = 944;

/** The places of a bake's transports file. */
export function decodeTransports(w: TransportsWire): TransportPlace[] {
    const text = (i: number) => (i >= 0 ? (w.text[i] ?? null) : null);
    return w.places.map(([kind, title, x, z, object, dir, npc, routes]) => ({
        key: `${x},${z},${kind},${title}`,
        kind: (w.kinds[kind] ?? "other") as TransportKind,
        title: text(title) ?? "",
        x,
        z,
        floor: Math.floor(z / FLOOR_TILES),
        object: object >= 0 ? {id: object, dir} : null,
        npc: npc >= 0 ? npc : null,
        routes: routes.map(([action, rx, rz, fare, needs, fx, fz]) => ({
            action: text(action) === "" ? null : text(action),
            x: rx,
            z: rz,
            fare: text(fare),
            needs: text(needs),
            // A bake from before routes carried their own origin: its place's tile.
            from: {x: fx ?? x, z: fz ?? z},
        })),
    }));
}
