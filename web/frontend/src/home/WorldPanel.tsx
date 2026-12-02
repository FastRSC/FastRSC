import {useEffect, useRef, useState, type KeyboardEvent} from "react";
import type {Realm, World} from "./api";
import {RealmSwitch} from "./RealmSwitch";
import {WorldList} from "./WorldList";

/** A panel's keys, its own `onKeyDown`: the arrows, Home and End move between its `rows`, Escape closes it. */
export function rowKeys(rows: string, onClose: () => void) {
    return (e: KeyboardEvent<HTMLElement>) => {
        const all = [...e.currentTarget.querySelectorAll<HTMLElement>(rows)];
        const at = all.indexOf(document.activeElement as HTMLElement);
        const to: Record<string, number> = {ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1};
        if (e.key in to && (at >= 0 || e.key === "ArrowDown")) {
            e.preventDefault();
            all[Math.max(0, Math.min(all.length - 1, to[e.key]))]?.focus();
        } else if (e.key === "Escape") {
            // The panel's own: a selection under it stays.
            e.preventDefault();
            e.stopPropagation();
            onClose();
        }
    };
}

type PanelRealm = Pick<Realm, "key" | "name" | "worlds">;

/**
 * A world button's panel, the map's and the browser client's: the play page's realm switch and world list, the realm
 * the watched world's until another is switched to. Each world is a link to `href`, a plain click picks it in place;
 * the arrows, Home and End move between the rows, Escape closes.
 */
export function WorldPanel({
    realms,
    worlds,
    watching,
    href,
    onPick,
    onClose,
    className,
}: {
    realms: readonly PanelRealm[];
    worlds: readonly World[] | null;
    watching: number | null;
    href: (world: number) => string;
    onPick: (world: number) => void;
    onClose: () => void;
    className?: string;
}) {
    const realmOf = (world: number | null) =>
        realms.find((r) => world != null && r.worlds.includes(world)) ?? realms.at(0);
    const [shown, setShown] = useState(() => realmOf(watching)?.key ?? null);
    const realm = realms.find((r) => r.key === shown) ?? realmOf(watching);
    const ref = useRef<HTMLDivElement>(null);
    // A finger's open puts no keyboard up: the row is focused, not the search.
    useEffect(() => {
        ref.current?.querySelector<HTMLElement>(".wl-row.on, .wl-row")?.focus();
    }, []);
    const onKey = rowKeys(".wl-row", onClose);
    if (realm == null) return null;
    return (
        <div
            className={"panel surface world-panel" + (className ? ` ${className}` : "")}
            role="dialog"
            aria-label="Worlds"
            data-control="worlds"
            ref={ref}
            onKeyDown={onKey}
        >
            {realms.length > 1 && (
                <RealmSwitch
                    realms={realms}
                    shown={realm.key}
                    href={(r) => href(realms.find((x) => x.key === r)?.worlds.at(0) ?? 0)}
                    onPick={setShown}
                />
            )}
            <WorldList realm={realm} worlds={worlds} selected={watching} href={href} onPick={onPick} />
        </div>
    );
}
