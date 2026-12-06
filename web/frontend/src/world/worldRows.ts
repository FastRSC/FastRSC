import type {World} from "../home/api";
import type {Realm} from "./realms";
import type {WorldInfo} from "./worldApi";

export interface Row {
    world: number;
    realm: Realm;
    info: WorldInfo | undefined;
}

/** Every realm's worlds, by the list the service sends, in the realms' order. */
export function worldRows(realms: readonly Realm[], worlds: readonly WorldInfo[]): Row[] {
    const info = new Map(worlds.map((w) => [w.world, w]));
    return realms.flatMap((realm) => realm.worlds.map((world): Row => ({world, realm, info: info.get(world)})));
}

/**
 * The worlds as the world list shows them: the website's (`/api/worlds`, for each world's tick and load), each one's
 * live state and count the map's socket's, the world button's, once it has sent them; full by the website's, while live;
 * pending by the website's.
 */
export function listedWorlds(
    realms: readonly Realm[],
    infos: readonly WorldInfo[],
    site: readonly World[] | null,
): World[] {
    const fromSite = new Map((site ?? []).map((w) => [w.world, w]));
    return worldRows(realms, infos).map(({world, realm, info}): World => {
        const s = fromSite.get(world);
        const live = info?.live ?? s?.live ?? false;
        return {
            world,
            realm: realm.key,
            name: s?.name ?? info?.name ?? "",
            live,
            players: info ? (info.live ? info.players : null) : (s?.players ?? null),
            full: live && (s?.full ?? false),
            tickMs: s?.tickMs ?? null,
            tick: s?.tick ?? null,
            browser: s?.browser ?? false,
            pending: s?.pending ?? false,
        };
    });
}
