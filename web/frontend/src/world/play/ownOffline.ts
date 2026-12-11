// The signed-in owner's characters of the shown realm that are offline, where their saves stand: the map draws each as
// a ghost there, whose card offers Play (docs/2026-11-24-world-map.md §7.8).
import {useEffect, useState} from "react";
import {fetchCharacter, fetchMe} from "../../home/api";

export interface OfflineCharacter {
    name: string;
    /** Its save's tile, z absolute. */
    x: number;
    z: number;
}

const NONE: readonly OfflineCharacter[] = [];

/** Read again on each change of realm, sign-in, or the set of the realm's characters online. */
export function useOwnOffline(realm: string, signedIn: boolean, online: string): readonly OfflineCharacter[] {
    const [list, setList] = useState<{of: string; list: readonly OfflineCharacter[]}>({of: "", list: NONE});
    const of = `${realm}\n${online}`;
    useEffect(() => {
        if (!signedIn) return;
        let alive = true;
        fetchMe()
            .then((me) => {
                const names = me.user.accounts.flatMap((a) =>
                    a.characters.filter((c) => c.realm === realm && c.online == null).map(() => a.name),
                );
                return Promise.all(
                    names.map((name) =>
                        fetchCharacter(realm, name).then(
                            (d): OfflineCharacter => ({name, x: d.x, z: d.y}),
                            () => null,
                        ),
                    ),
                );
            })
            .then(
                (found) => {
                    if (alive) setList({of, list: found.filter((c): c is OfflineCharacter => c !== null)});
                },
                () => undefined,
            );
        return () => {
            alive = false;
        };
    }, [realm, signedIn, of]);
    return signedIn && list.of === of ? list.list : NONE;
}
