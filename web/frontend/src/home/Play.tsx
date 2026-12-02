import {useState, type MouseEvent, type ReactNode} from "react";
import {Icon} from "@world3d/ui/icons";
import {type Me, type Realm, type World} from "./api";
import {FULL, PLAY} from "./content";
import {RealmSwitch} from "./RealmSwitch";
import {PageIcon} from "./icons";
import {SYSTEMS, defaultWorld, detectOs, launcherFor, type Os} from "./logic";
import {num} from "./numbers";
import {follow, plainClick} from "./router";
import {Sk} from "./Skeleton";
import {WorldList} from "./WorldList";

/**
 * A realm's play page: its worlds to pick from, the busiest picked first, and three big cards for the world picked:
 * the browser client, the map, and the launcher (for the browser's own system, the others a click away), downloaded from
 * the latest GitHub release; a browser whose system it cannot tell is offered the others. The browser client's card
 * brings the characters under the page to the front (`onPlay`), whose rows' Play start it as that character; signed out, it opens the client's page, which signs in first. Signed in, a new
 * account's row under the worlds.
 */
export function Play({
    realm: realmKey,
    world: asked,
    worlds,
    realms,
    me,
    newAccount = null,
    onPlay,
}: {
    /** The realm, when the address names it rather than a world. */
    realm: string | null;
    world: number | null;
    worlds: World[] | null;
    realms: Realm[];
    me: Me | null;
    newAccount?: ReactNode;
    onPlay?: () => void;
}) {
    const here = detectOs(navigator.userAgent);
    const [os, setOs] = useState<Os | null>(here);
    const realm =
        realms.find((r) => r.key === realmKey) ?? realms.find((r) => asked != null && r.worlds.includes(asked)) ?? null;
    const world = asked ?? (realm ? defaultWorld(realm.worlds, worlds) : null);
    const w = worlds?.find((x) => x.world === world) ?? null;
    const launcher = launcherFor(os);
    const osName = SYSTEMS.find((s) => s.key === os)?.name ?? "";
    if (realm == null || world == null) {
        return (
            <main className="pl-page">
                <section className="card pl-card">
                    <p className="muted">{asked != null ? `No world ${asked}.` : "No such realm."}</p>
                </section>
            </main>
        );
    }
    return (
        <main className="pl-page">
            <div className="page-head pl-head">
                <a className="btn ghost icon" href="/" onClick={follow} aria-label="Home">
                    <Icon name="back" />
                </a>
                <RealmSwitch realms={realms} shown={realm.key} href={(r) => `/worlds/${encodeURIComponent(r)}`} />
                <h1 className="num">World {world}</h1>
                <span className="spacer" />
                {worlds == null && (
                    <span className="chip" aria-hidden>
                        <Sk w={36} />
                    </span>
                )}
                {w?.players != null && (
                    <span className="chip">
                        <span className="dot" />
                        <b className="num">{w.full ? FULL : num(w.players)}</b>
                    </span>
                )}
            </div>
            <div className={"pl-split" + (newAccount != null ? " with-new" : "")}>
                <section className="card pl-worlds" aria-label="Worlds">
                    <WorldList realm={realm} worlds={worlds} selected={world} />
                </section>
                {newAccount != null && <div className="pl-new">{newAccount}</div>}
                <div className="pl-cards">
                    {worlds == null ? (
                        <div className="card pl-big" aria-busy>
                            <span className="pl-big-head">
                                <PageIcon name="play" size={24} />
                                <b>{PLAY.browser.title}</b>
                            </span>
                            <span className="muted">
                                <Sk w="80%" />
                            </span>
                            <span className="btn lg" aria-hidden>
                                <Sk w={96} />
                            </span>
                        </div>
                    ) : w?.browser ? (
                        <a
                            className="card pl-big primary"
                            href={me != null ? "#characters" : `/play/web?world=${world}`}
                            onClick={
                                me != null && onPlay
                                    ? (e: MouseEvent<HTMLAnchorElement>) => {
                                          if (!plainClick(e)) return;
                                          e.preventDefault();
                                          onPlay();
                                      }
                                    : undefined
                            }
                        >
                            <span className="pl-big-head">
                                <PageIcon name="play" size={24} />
                                <b>{PLAY.browser.title}</b>
                            </span>
                            <span className="muted">{PLAY.browser.line}</span>
                            <span className="btn primary lg">{PLAY.browser.button}</span>
                        </a>
                    ) : (
                        <div className="card pl-big off" aria-disabled="true">
                            <span className="pl-big-head">
                                <PageIcon name="play" size={24} />
                                <b>{PLAY.browser.title}</b>
                            </span>
                            <span className="muted">{PLAY.browser.off}</span>
                            <span className="btn lg" aria-hidden>
                                {PLAY.browser.button}
                            </span>
                        </div>
                    )}
                    <a className="card pl-big" href={`/map?world=${world}`}>
                        <span className="pl-big-head">
                            <PageIcon name="map" size={24} />
                            <b>{PLAY.map.title}</b>
                        </span>
                        <span className="muted">{PLAY.map.line}</span>
                        <span className="btn lg">{PLAY.map.button}</span>
                    </a>
                    <div className="card pl-big">
                        <span className="pl-big-head">
                            <PageIcon name="download" size={24} />
                            <b>{PLAY.launcher.title}</b>
                        </span>
                        <span className="muted">{PLAY.launcher.line}</span>
                        {launcher ? (
                            <a className="btn primary lg" href={launcher}>
                                {PLAY.launcher.button(osName)}
                            </a>
                        ) : (
                            <button type="button" className="btn lg" disabled>
                                {PLAY.launcher.other}
                            </button>
                        )}
                        <div className="pl-other" role="group" aria-label={PLAY.launcher.other}>
                            {SYSTEMS.filter((s) => s.key !== os).map((s) => (
                                <button type="button" key={s.key} onClick={() => setOs(s.key)}>
                                    {s.name}
                                </button>
                            ))}
                        </div>
                    </div>
                </div>
            </div>
        </main>
    );
}
