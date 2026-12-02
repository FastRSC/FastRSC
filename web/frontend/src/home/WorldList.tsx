import {useState, type MouseEvent} from "react";
import {Icon} from "@world3d/ui/icons";
import {ClearableInput} from "@world3d/ui/ClearableInput";
import type {Realm, World} from "./api";
import {useSite} from "./boot";
import {FULL} from "./content";
import {loadText, sortWorlds, tickHealth, worldLoad, worldNameExtra, type WorldSort} from "./logic";
import {num} from "./numbers";
import {follow, plainClick} from "./router";
import {Sk, skRows} from "./Skeleton";
import "./worldlist.css";

/** The columns, in their order: each heading sorts the list by its column. */
const COLUMNS: {key: WorldSort; label: string}[] = [
    {key: "world", label: "World"},
    {key: "players", label: "Players"},
    {key: "load", label: "Load"},
];

const playHref = (world: number) => `/play/${world}`;

/**
 * A realm's worlds, dense, sorted by the column whose heading was clicked (players to start), each a link to `href` (its play page unless given); `selected` the one shown.
 * With `onPick`, a plain click picks the world in place instead.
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
    const [by, setBy] = useState<WorldSort>("players");
    const [q, setQ] = useState("");
    const all = (worlds ?? []).filter((w) => w.realm === realm.key);
    const max = Math.max(1, ...all.map((w) => w.players ?? 0));
    const needle = q.trim().toLowerCase();
    // The realm's tick, for a world whose feed does not say its own.
    const realmTickMs = useSite()?.realms.find((r) => r.realm === realm.key)?.tickMs ?? null;
    const list = sortWorlds(all, by, realmTickMs).filter(
        (w) => needle === "" || String(w.world).includes(needle) || w.name.toLowerCase().includes(needle),
    );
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
            <div className="wl-tools">
                <label className="field wl-find">
                    <Icon name="search" />
                    <ClearableInput value={q} placeholder="World" onChange={(e) => setQ(e.target.value)} />
                </label>
            </div>
            <div className="wl-head">
                {COLUMNS.map((c) => (
                    <button
                        type="button"
                        key={c.key}
                        className={by === c.key ? "on" : undefined}
                        aria-pressed={by === c.key}
                        onClick={() => setBy(c.key)}
                    >
                        {c.label}
                    </button>
                ))}
            </div>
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
                            <span className="wl-t">
                                <Sk w={32} />
                            </span>
                            <span />
                        </div>
                    ))}
                {list.map((w) => (
                    <a
                        key={w.world}
                        className={"wl-row" + (w.live ? "" : " off") + (w.world === selected ? " on" : "")}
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
                            <span className="num">
                                {w.full ? FULL : w.players != null ? num(w.players) : w.live ? "—" : "off"}
                            </span>
                        </span>
                        <span className={`num wl-t ${tickHealth(w, realmTickMs)}`}>
                            {loadText(worldLoad(w, realmTickMs))}
                        </span>
                        <Icon name="chev" />
                    </a>
                ))}
            </div>
        </div>
    );
}
