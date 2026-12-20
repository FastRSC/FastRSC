import {useRef, useState, type ReactNode} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {type CardMapView, fetchActivity, type Realm, type RealmFigures, type SiteRealm, type World} from "./api";
import {boot, useSite} from "./boot";
import {HEADLINE, NEWS, NEWS_ON_HOME, OFFLINE, ONLINE, UNKNOWN} from "./content";
import {PageIcon} from "./icons";
import {cardMapHref, linkAttrs, xpRate} from "./logic";
import {num} from "./numbers";
import {NewsList} from "./News";
import RealmView3d, {frameUrl} from "./RealmView3d";
import {useOnScreen, useRealmShot} from "./realmWarm";
import {follow} from "./router";
import {Sk, SkFill} from "./Skeleton";
import {usePoll} from "./useData";

const ACTIVITY_EVERY_MS = 60_000;

/** The players a realm's worlds count; null while no world of it has a count. The card's count until its first shot. */
export function realmPlayers(worlds: readonly World[] | null, realm: string): number | null {
    const counts = (worlds ?? []).filter((w) => w.realm === realm && w.players != null);
    return counts.length === 0 ? null : counts.reduce((s, w) => s + (w.players ?? 0), 0);
}

/** A figure on a card: its value over its label, as wide as `size` at least, so it holds still as it comes in. */
function Figure({
    value,
    label,
    live,
    size = "9,999",
}: {
    value: ReactNode;
    label: string;
    live?: boolean;
    size?: string;
}) {
    return (
        <span className={"fig" + (live ? " live" : "")}>
            <b className="num">
                {live && <span className="dot" />}
                <span className="fig-v">
                    <span className="fig-size" aria-hidden>
                        {size}
                    </span>
                    <span>{value}</span>
                </span>
            </b>
            <small>{label}</small>
        </span>
    );
}

/** The frames' views a card keeps, the newest: the one it shows is among them. */
const VIEWS_KEPT = 4;

/**
 * A realm: the whole card one link to its play page but for its label, a link of its own where the site's setting
 * names one, over a live view of its crowd in 3D (a placeholder while it has no frame), with a link of its own to the
 * map on what the frame shown shows, in figures; its label (the site's setting) beside its name, and its tick and XP
 * rate its conf's. Its shot, asked while it is on screen, brings its online count each time.
 */
function RealmCard({
    realm,
    worlds,
    figures,
    facts,
    known,
}: {
    realm: Realm;
    worlds: World[] | null;
    figures: RealmFigures | null;
    facts: SiteRealm | null;
    /** Whether the realms' figures and the site's facts have come: until then, each figure of theirs is still to come. */
    known: {activity: boolean; site: boolean};
}) {
    const cardRef = useRef<HTMLDivElement>(null);
    const shot = useRealmShot(realm.key, useOnScreen(cardRef));
    // Each shot's frame's view by the frame's address, so the map link names the frame shown, which follows the shot's.
    const [views] = useState(() => new Map<string, CardMapView>());
    const [shownFrame, setShownFrame] = useState<string | null>(null);
    if (shot?.frame != null && shot.view != null) {
        const url = frameUrl(realm.key, shot.frame);
        if (!views.has(url)) {
            views.set(url, shot.view);
            for (const old of [...views.keys()].slice(0, Math.max(0, views.size - VIEWS_KEPT))) views.delete(old);
        }
    }
    const shownView = shownFrame == null ? undefined : views.get(shownFrame);
    const players = shot ? shot.count : realmPlayers(worlds, realm.key);
    // Down once the worlds are known and none of the realm's is live; until then, as if up.
    const offline = worlds != null && !worlds.some((w) => w.realm === realm.key && w.live);
    const rate = facts ? xpRate(facts.combatXpRate, facts.skillingXpRate) : null;
    const toCome = <Sk w="2.5em" />;
    return (
        <div ref={cardRef} className="hm-realm card" data-realm={realm.key}>
            <a
                className="hm-realm-link"
                href={`/worlds/${encodeURIComponent(realm.key)}`}
                onClick={follow}
                aria-label={`${realm.name}: play`}
            />
            {shot?.frame != null ? (
                <RealmView3d realm={realm.key} frame={shot.frame} onShown={setShownFrame} />
            ) : (
                <div className="rv">
                    <SkFill />
                </div>
            )}
            {shownView && (
                <a className="btn surface icon hm-realm-map" href={cardMapHref(shownView)} aria-label="Map">
                    <PageIcon name="map" />
                </a>
            )}
            <div className="hm-realm-text">
                <div className="hm-realm-name">
                    <h2 className={`realm-tag ${realm.key}`}>{realm.name}</h2>
                    {facts?.label &&
                        (facts.labelHref ? (
                            <a
                                className="chip surface hm-label"
                                href={facts.labelHref}
                                onClick={follow}
                                {...linkAttrs(facts.labelHref)}
                            >
                                {facts.label}
                            </a>
                        ) : (
                            <span className="chip surface hm-label">{facts.label}</span>
                        ))}
                </div>
                <div className="hm-figs">
                    {offline ? (
                        <span className="fig hm-offline">
                            <b>
                                <span className="dot down" />
                                {OFFLINE}
                            </b>
                        </span>
                    ) : (
                        <>
                            <Figure
                                value={
                                    players != null ? num(players) : shot == null && worlds == null ? toCome : UNKNOWN
                                }
                                label={ONLINE}
                                live
                            />
                            <Figure
                                value={figures ? num(figures.recent) : known.activity ? UNKNOWN : toCome}
                                label="in 48 h"
                            />
                            <Figure
                                value={rate?.value ?? (known.site ? UNKNOWN : toCome)}
                                label={rate?.label ?? "XP"}
                            />
                            <Figure
                                value={facts ? `${num(facts.tickMs)} ms` : known.site ? UNKNOWN : toCome}
                                label="tick"
                                size="999 ms"
                            />
                        </>
                    )}
                    <span className="btn primary lg hm-play">
                        <PageIcon name="play" />
                        Play
                    </span>
                </div>
            </div>
        </div>
    );
}

/**
 * The home page: the realms, each a big card over a live view of its map, in figures, that leads to its play page;
 * the latest news.
 */
export function Home({realms, worlds}: {realms: Realm[]; worlds: World[] | null}) {
    const activity = usePoll(fetchActivity, ACTIVITY_EVERY_MS, "", boot()?.activity ?? null);
    const figures = (realm: string) => activity?.realms.find((a) => a.realm === realm) ?? null;
    const site = useSite();
    const facts = (realm: string) => site?.realms.find((f) => f.realm === realm) ?? null;
    return (
        <main className="hm-main">
            <div className="hm-hero">
                <h1 className="hm-headline">
                    {HEADLINE.name} <span>· {HEADLINE.tagline}</span>
                </h1>
            </div>
            <div className="hm-realms" id="realms">
                {realms.map((r) => (
                    <RealmCard
                        key={r.key}
                        realm={r}
                        worlds={worlds}
                        figures={figures(r.key)}
                        facts={facts(r.key)}
                        known={{activity: activity != null, site: site != null}}
                    />
                ))}
            </div>
            <div className="hm-below">
                <section className="card hm-news">
                    <h3 className="hm-small-title">
                        News
                        <span className="spacer" />
                        <a href="/news" onClick={follow} className="hm-more">
                            All
                            <Icon name="chev" size={14} />
                        </a>
                    </h3>
                    <NewsList items={NEWS.slice(0, NEWS_ON_HOME)} />
                </section>
            </div>
        </main>
    );
}
