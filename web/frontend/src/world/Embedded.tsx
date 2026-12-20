import "leaflet/dist/leaflet.css";
import "@rsc-map-renderer/livemap/livemap.css";
import "./world.css";
import type {SharedCamera} from "@rsc-map-renderer/world3d";
import App from "./App";
import type {GameTile} from "./gameTile";
import type {Realm} from "./realms";
import {usePageSession} from "../pageState";
import {MAP_LINK} from "../live/mapLink";

/**
 * The world map inside another page: the view alone, filling the box it is put in, opened on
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
            session={usePageSession()}
            address={address}
            camera={camera}
            embedded
            onTeleport={onTeleport}
            ghost={ghost}
        />
    );
}
