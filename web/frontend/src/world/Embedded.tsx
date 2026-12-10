import "leaflet/dist/leaflet.css";
import "@livemap/livemap.css";
import "./world.css";
import type {SharedCamera} from "@world3d";
import App from "./App";
import type {GameTile} from "./gameTile";
import type {Realm} from "./realms";
import {useLiveSession} from "../live/LiveProvider";
import {MAP_LINK} from "../live/mapLink";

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
    ghost = null,
}: {
    realms: readonly Realm[];
    realm: Realm;
    address: URLSearchParams;
    camera: SharedCamera | null;
    onTeleport: ((to: GameTile) => void) | null;
    /** The offline character's ghost as the page holds it now (App's `ghost`). */
    ghost?: {x: number; z: number; look: string | null} | null;
}) {
    return (
        <App
            realms={realms}
            initialRealm={realm}
            transport={MAP_LINK}
            session={useLiveSession()}
            address={address}
            camera={camera}
            embedded
            onTeleport={onTeleport}
            ghost={ghost}
        />
    );
}
