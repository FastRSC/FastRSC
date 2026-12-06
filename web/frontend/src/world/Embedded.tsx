import "leaflet/dist/leaflet.css";
import "@livemap/livemap.css";
import "./world.css";
import type {SharedCamera} from "@world3d";
import App from "./App";
import type {GameTile} from "./gameTile";
import type {Realm} from "./realms";
import {useLiveSession, useMapTransport} from "../live/LiveProvider";

/**
 * The world map inside another page, on that page's socket: the view alone, filling the box it is put in, opened on
 * `address` (`/map`'s query) and `camera`. A chunk of its own, loaded as a page first shows a map.
 */
export default function EmbeddedMap({
    realms,
    realm,
    address,
    camera,
    onTeleport,
}: {
    realms: readonly Realm[];
    realm: Realm;
    address: URLSearchParams;
    camera: SharedCamera | null;
    onTeleport: ((to: GameTile) => void) | null;
}) {
    return (
        <App
            realms={realms}
            initialRealm={realm}
            transport={useMapTransport()}
            session={useLiveSession()}
            address={address}
            camera={camera}
            embedded
            onTeleport={onTeleport}
        />
    );
}
