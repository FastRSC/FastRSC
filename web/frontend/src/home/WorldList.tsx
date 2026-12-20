import {useState, type MouseEvent} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import type {Realm, World} from "./api";
import {FULL} from "./content";
import {WORLDS_FIRST, sortClick, sortWorlds, worldNameExtra, type Sort, type SortColumn, type WorldSort} from "./logic";
import {num} from "./numbers";
import {follow, plainClick} from "./router";
import {Sk, skRows} from "./Skeleton";
import {SortHead} from "./SortHead";
import "./worldlist.css";

const COLUMNS: SortColumn<WorldSort>[] = [
    {key: "world", label: "World"},
    {key: "players", label: "Players", desc: true},
];

const playHref = (world: number) => `/play/${world}`;

/**
 * A realm's worlds, dense, each row the whole of it a link to `href` (its play page unless given); `selected` the one
 * shown. The headings sort it (the busiest first to start). With `onPick`, a plain click picks the world in place instead.
 */
export function WorldList({
    realm,
    worlds,
    selected,
    href = playHref,
    onPick,
}: {
    /** Its `worlds`, where given, the rows kept while the list is still to come. */
    realm: Pick<Realm, "key" | "name"> & {worlds?: readonly number[]};
    worlds: readonly World[] | null;
    selected: number | null;
    href?: (world: number) => string;
    onPick?: (world: number) => void;
}) {
    const [sort, setSort] = useState<Sort<WorldSort>>(WORLDS_FIRST);
    const all = (worlds ?? []).filter((w) => w.realm === realm.key);
    const max = Math.max(1, ...all.map((w) => w.players ?? 0));
    const list = sortWorlds(all, sort);
    const click = (world: number) =>
        onPick
            ? (e: MouseEvent<HTMLAnchorElement>) => {
                  if (!plainClick(e)) return;
                  e.preventDefault();
                  onPick(world);
              }
            : follow;
    return (
        <div className="wl">
            <SortHead
                className="wl-head"
                columns={COLUMNS}
                sort={sort}
                onSort={(c) => setSort((s) => sortClick(s, c.key, c.desc ?? false))}
            />
            <div className="wl-rows" aria-busy={worlds == null || undefined}>
                {worlds == null &&
                    skRows(Math.max(1, realm.worlds?.length ?? 3)).map((i) => (
                        <div key={i} className="wl-row" aria-hidden>
                            <span className="wl-n">
                                <Sk w={36} />
                            </span>
                            <span className="wl-pl">
                                <Sk w={28} />
                            </span>
                            <span />
                        </div>
                    ))}
                {list.map((w) => (
                    <a
                        key={w.world}
                        className={"wl-row" + (w.live || w.pending ? "" : " off") + (w.world === selected ? " on" : "")}
                        aria-current={w.world === selected ? "page" : undefined}
                        href={href(w.world)}
                        onClick={click(w.world)}
                    >
                        <span className="wl-n">
                            <b className="num">{w.world}</b>
                            {worldNameExtra(w.name, w.world, realm) != null && (
                                <span className="muted">{worldNameExtra(w.name, w.world, realm)}</span>
                            )}
                        </span>
                        <span className="wl-pl">
                            {w.players != null && <i style={{width: `${(w.players / max) * 100}%`}} />}
                            {w.pending ? (
                                <Sk w={28} />
                            ) : (
                                <span className="num">
                                    {w.full ? FULL : w.players != null ? num(w.players) : w.live ? "—" : "off"}
                                </span>
                            )}
                        </span>
                        <Icon name="chev" />
                    </a>
                ))}
            </div>
        </div>
    );
}
