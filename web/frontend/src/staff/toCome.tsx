import type {Realm, World} from "../home/api";
import type {StaffRoute} from "../home/router";
import {nameWidth, Sk, skRows} from "../home/Skeleton";
import {SortHead} from "../home/SortHead";
import {characterColumns, CHARACTERS_FIRST, LOGIN_COLUMNS, LOGINS_FIRST, readSort} from "./logic";
import {WorldsStrip} from "./Worlds";

/** A column of a table still to come: its value's width, px, whether it is right-aligned, and its cell's own class. */
export interface ColToCome {
    w: number;
    r?: boolean;
    cls?: string;
    /** A column of names, each row's its own width. */
    name?: boolean;
}

/** A table's rows still to come, `n` of them in its columns (`cls`, the table's row class), each value a block. */
export function RowsToCome({cls, cols, n = 5}: {cls: string; cols: readonly ColToCome[]; n?: number}) {
    return skRows(n).map((i) => (
        <div key={i} className={`st-row ${cls}`} aria-hidden>
            {cols.map((c, j) => (
                <span key={j} className={[c.r ? "r" : "", c.cls ?? ""].join(" ").trim() || undefined}>
                    <Sk w={c.name ? nameWidth(i + j) : c.w} />
                </span>
            ))}
        </div>
    ));
}

/** The staff rows' columns (`ActionRows`). */
export const ACTION_COLS: readonly ColToCome[] = [
    {w: 104},
    {w: 88},
    {w: 64, name: true},
    {w: 64, name: true},
    {w: 20, r: true},
    {w: 160, cls: "st-act-detail"},
];

/** The player's sessions' columns, without the address. */
export const SESSION_COLS: readonly ColToCome[] = [
    {w: 104},
    {w: 72, name: true},
    {w: 20, r: true},
    {w: 32, r: true},
    {w: 56},
    {w: 96},
];

/** The player's characters' columns, without the tile and the address. */
export const CHARACTER_COLS: readonly ColToCome[] = [
    {w: 72, name: true},
    {w: 20, r: true},
    {w: 32, r: true},
    {w: 16, r: true},
    {w: 20, r: true},
    {w: 28, r: true},
];

/** A realm's characters' columns, the address's last where shown. */
export const LISTED_CHARACTER_COLS = (ips: boolean): readonly ColToCome[] => [
    {w: 96, name: true},
    {w: 120, name: true},
    {w: 40},
    {w: 20, r: true},
    {w: 104},
    {w: 104},
    {w: 20, r: true},
    ...(ips ? [{w: 72, r: true, cls: "st-ip"}] : []),
];

/** The logins' columns. */
export const LISTED_LOGIN_COLS: readonly ColToCome[] = [
    {w: 120, name: true},
    {w: 96, name: true},
    {w: 56},
    {w: 104},
    {w: 104},
];

/** What the viewer's capabilities let them give a player from its head, the sanction row's controls. */
export interface SanctionsToCome {
    mute: boolean;
    ban: boolean;
    banRelated: boolean;
}

/** The sanction row's controls `capabilities` offer. */
export const sanctionsOf = (capabilities: readonly string[]): SanctionsToCome => ({
    mute: capabilities.includes("mute"),
    ban: capabilities.includes("ban"),
    banRelated: capabilities.includes("ban_related"),
});

/**
 * The player's head while it is still to come: who, the rank and the id, the sanction row the viewer's capabilities
 * offer, then the facts most have, each a block.
 */

export function HeaderToCome({sanctions}: {sanctions: SanctionsToCome}) {
    const any = sanctions.mute || sanctions.ban || sanctions.banRelated;
    return (
        <section className="card st-card st-player" aria-hidden>
            <div className="st-who">
                <Sk w={24} h={24} className="sk-round" />
                <h1>
                    <Sk w={140} />
                </h1>
                <Sk w={72} h={20} className="sk-round" />
                <Sk w={32} />
            </div>
            {any && (
                <div className="st-sanction">
                    <Sk w={88} h={28} className="sk-btn" />
                    <span className="st-reason">
                        <Sk w="100%" h={28} className="sk-btn" />
                    </span>
                    {sanctions.mute && <Sk w={62} />}
                    {(sanctions.mute || sanctions.banRelated) && <Sk w={64} />}
                    {sanctions.mute && <Sk w={52} h={28} className="sk-btn" />}
                    {sanctions.mute && <Sk w={92} h={28} className="sk-btn" />}
                    {sanctions.ban && <Sk w={44} h={28} className="sk-btn" />}
                </div>
            )}
            <div className="st-facts">
                {[
                    [56, 104],
                    [48, 40],
                    [56, 120],
                ].map(([label, value], i) => (
                    <div key={i}>
                        <small>
                            <Sk w={label} />
                        </small>
                        <b>
                            <Sk w={value} />
                        </b>
                    </div>
                ))}
            </div>
        </section>
    );
}

/**
 * The staff page while its code is still to come (it is loaded when first shown): the links and the worlds over the
 * page's first card: the player's head on a player's page, the audit's filters, a list's realms, filter and rows, or the
 * IP form's row.
 */
export function StaffToCome({
    route,
    realms,
    worlds,
    capabilities,
}: {
    route: StaffRoute;
    realms: readonly Realm[];
    worlds: readonly World[] | null;
    capabilities: readonly string[];
}) {
    const ips = capabilities.includes("see_private");
    return (
        <main className="st-page" data-staff={route.view} aria-busy>
            <div className="st-head">
                <div className="seg links st-nav" aria-hidden>
                    <Sk w={96} className="sk-ctl" />
                    <Sk w={66} className="sk-ctl" />
                    <Sk w={58} className="sk-ctl" />
                </div>
                <span className="spacer" />
                <WorldsStrip worlds={worlds} />
            </div>
            {route.view === "player" || route.view === "user" ? (
                <HeaderToCome sanctions={sanctionsOf(capabilities)} />
            ) : route.view === "audit" ? (
                <section className="card st-card" aria-hidden>
                    <div className="st-filters">
                        {skRows(4).map((i) => (
                            <span key={i} className="st-filter">
                                <Sk w={48} />
                                <Sk w="100%" className="sk-btn" />
                            </span>
                        ))}
                        <Sk w={64} className="sk-btn" />
                    </div>
                </section>
            ) : route.view === "characters" || route.view === "logins" ? (
                // The list's head as the page draws it, in the address's order, its rows to come under it.
                <section className="card st-card" aria-hidden inert>
                    <div className="st-tools">
                        {route.view === "characters" && <Sk w={realms.length * 80} className="sk-ctl" />}
                        <Sk w={420} className="sk-btn" />
                    </div>
                    {route.view === "characters" ? (
                        <>
                            <SortHead
                                className={"st-thead st-clist" + (ips ? " ips" : "")}
                                columns={characterColumns(ips)}
                                sort={readSort(location.search, characterColumns(ips), CHARACTERS_FIRST)}
                                rest={0}
                                onSort={() => undefined}
                            />
                            <RowsToCome cls={"st-clist" + (ips ? " ips" : "")} cols={LISTED_CHARACTER_COLS(ips)} />
                        </>
                    ) : (
                        <>
                            <SortHead
                                className="st-thead st-llist"
                                columns={LOGIN_COLUMNS}
                                sort={readSort(location.search, LOGIN_COLUMNS, LOGINS_FIRST)}
                                rest={0}
                                onSort={() => undefined}
                            />
                            <RowsToCome cls="st-llist" cols={LISTED_LOGIN_COLS} />
                        </>
                    )}
                </section>
            ) : (
                <section className="card st-card" aria-hidden>
                    <div className="st-tools">
                        <Sk w={420} className="sk-btn" />
                    </div>
                </section>
            )}
        </main>
    );
}
