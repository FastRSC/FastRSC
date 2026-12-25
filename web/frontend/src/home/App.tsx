import {lazy, Suspense, useEffect, useState} from "react";
import {WORLDS_EVERY_MS, fetchWorlds, type Realm} from "./api";
import {Account} from "./Account";
import {Auctions} from "./Auctions";
import {Characters, NewAccount} from "./Characters";
import {ClientPage} from "./ClientPage";
import {Hiscores} from "./Hiscores";
import {HiscorePlayer} from "./HiscorePlayer";
import {LinkApprove} from "./LinkApprove";
import {Home} from "./Home";
import {Footer, InfoPageView} from "./InfoPage";
import {News} from "./News";
import {Login} from "./Login";
import {
    CHARACTERS_EVERY_MS,
    defaultWorld,
    nameParam,
    playRealm as lastPlayRealm,
    rows,
    safeReturn,
    sameName,
    sawRealm,
} from "./logic";
import {Play} from "./Play";
import {navigate, parse, showHash, useLocation, type Route} from "./router";
import {boot, useMe} from "./boot";
import {SiteTabBar, SiteTopBar, type SiteTab} from "./SiteBar";
import {usePoll} from "./useData";
import {Welcome} from "./Welcome";
import {StaffToCome} from "../staff/toCome";
import {parseStoreParam} from "./bots/logic";
import "../staff/staff.css";

// The staff pages' code, loaded only when one is shown; their styles are the page's, for what shows while it comes.
const StaffPage = lazy(() => import("../staff/StaffPage"));
// The bots pages, fetched once the page is idle for a signed-in user, so a click on Bots finds them there.
const botsPages = () => import("./bots/pages");
const Bots = lazy(() => botsPages().then((m) => ({default: m.Bots})));
const BotPage = lazy(() => botsPages().then((m) => ({default: m.BotPage})));
const Memory = lazy(() => botsPages().then((m) => ({default: m.Memory})));

function tabOf(r: Route): SiteTab {
    switch (r.page) {
        case "staff":
            return "staff";
        case "account":
        case "login":
        case "welcome":
            return "me";
        case "hiscores":
        case "player":
            return "hiscores";
        case "auctions":
            return "auctions";
        case "bots":
        case "bot":
        case "memory":
            return "bots";
        case "info":
            return r.path === "/rules" ? "rules" : "faq";
        case "worlds":
        case "lastWorlds":
        case "play":
        case "characters":
            return "play";
        default:
            return null;
    }
}

/** The website's home page and the pages it leads to, over the realms `/api/realms` named as the page opened. */
export function App({realms}: {realms: Realm[]}) {
    const path = useLocation();
    const parsed = parse(path.split("?")[0]);
    const query = new URLSearchParams(path.includes("?") ? path.slice(path.indexOf("?")) : "");
    const worlds = usePoll(fetchWorlds, WORLDS_EVERY_MS, "", boot()?.worlds ?? null);
    // The play page's characters are live: who is online, and when each last played.
    const charactersShown = ["worlds", "lastWorlds", "play", "characters"].includes(parsed.page);
    const me = useMe(charactersShown ? CHARACTERS_EVERY_MS : null);
    const signedOut = me.signedOut;
    const user = me.data;
    const signedIn = user != null;
    useEffect(() => {
        if (!signedIn) return;
        const id = requestIdleCallback(() => void botsPages());
        return () => cancelIdleCallback(id);
    }, [signedIn]);
    // The characters are the play page's lower half: /characters is the play page of the realm of the character it names,
    // else of the one last played, else the first realm's, scrolled to them.
    const characterRealm = (realm: string | null, name: string | null): string | null => {
        const all = rows(user?.user.accounts ?? []);
        const named =
            realm == null || name == null ? null : all.find((c) => c.realm === realm && sameName(c.account, name));
        const last = [...all].sort((x, y) => y.lastSeenMs - x.lastSeenMs).at(0);
        return named?.realm ?? last?.realm ?? realms.at(0)?.key ?? null;
    };
    const charactersAt =
        parsed.page === "characters" && user != null ? characterRealm(parsed.realm, parsed.name) : null;
    // Play (/worlds) is the play page of the realm this browser showed last, else the first realm's.
    const lastAt = parsed.page === "lastWorlds" ? lastPlayRealm(realms) : null;
    const shown = charactersAt ?? lastAt;
    const route: Route = shown != null ? {page: "worlds", realm: shown} : parsed;
    useEffect(() => {
        if (lastAt == null || parsed.page !== "lastWorlds") return;
        navigate(`/worlds/${encodeURIComponent(lastAt)}${location.search}${location.hash}`, true);
    });
    // /staff is the characters list, its query kept: /staff?q= is the list filtered.
    useEffect(() => {
        if (parsed.page !== "staff" || !/^\/staff\/?$/.test(location.pathname)) return;
        navigate(`/staff/characters${location.search}${location.hash}`, true);
    });
    const seenRealm =
        route.page === "worlds"
            ? (realms.find((r) => r.key === route.realm)?.key ?? null)
            : route.page === "play"
              ? (realms.find((r) => r.worlds.includes(route.world))?.key ?? null)
              : null;
    useEffect(() => {
        if (seenRealm != null) sawRealm(seenRealm);
    }, [seenRealm]);
    const openName = parsed.page === "characters" ? parsed.name : nameParam(query, "c");
    useEffect(() => {
        if (charactersAt == null || parsed.page !== "characters") return;
        const q: string[] = [];
        if (parsed.name != null) q.push(`c=${encodeURIComponent(parsed.name)}`);
        const made = query.get("new");
        if (made) q.push(`new=${encodeURIComponent(made)}`);
        navigate(
            `/worlds/${encodeURIComponent(charactersAt)}${q.length > 0 ? `?${q.join("&")}` : ""}#characters`,
            true,
        );
    });
    // A page loaded at #characters: scrolled there once drawn.
    useEffect(() => showHash(), []);

    // Back from a provider's sign-in: its outcome read, then dropped from the address.
    useEffect(() => {
        const q = new URLSearchParams(location.search);
        if (q.get("login") === "ok") {
            q.delete("login");
            const rest = q.toString();
            navigate(location.pathname + (rest ? `?${rest}` : ""), true);
            me.reload();
        }
    }, [path, me]);

    // A user who owns no account makes their first before their characters and the play pages open; their account page
    // and the site's public pages stay open. The page's boot facts say so from the first paint. Made here, the step lets
    // them on before the user's answer is asked again.
    const [firstMade, setFirstMade] = useState(false);
    const [made, setMade] = useState<string | null>(null);
    // The characters brought to the front on this page, and where they stood: left behind with the page.
    const [picking, setPicking] = useState<{at: string; from: DOMRect} | null>(null);
    const needsFirst = user != null && user.needsFirstCharacter && !firstMade;
    const gated =
        needsFirst &&
        (parsed.page === "characters" || route.page === "worlds" || route.page === "play" || route.page === "client");
    // The page asked for, without a sign-in's outcome: where the sign-in or the first-character step goes back to.
    const asked = (() => {
        const q = new URLSearchParams(query);
        q.delete("login");
        const rest = q.toString();
        return path.split("?")[0] + (rest ? `?${rest}` : "");
    })();
    const back = safeReturn(query.get("return"));
    useEffect(() => {
        if (gated) navigate(`/welcome?return=${encodeURIComponent(asked)}`, true);
        else if (route.page === "welcome" && user != null && !needsFirst) navigate(back ?? "/characters", true);
    }, [gated, route.page, user, needsFirst, asked, back]);

    const tab = tabOf(route);
    const needsUser =
        parsed.page === "characters" ||
        route.page === "account" ||
        route.page === "welcome" ||
        route.page === "client" ||
        route.page === "staff" ||
        route.page === "link" ||
        route.page === "bots" ||
        route.page === "bot" ||
        route.page === "memory";
    // Signed out, a page of the user's goes to the login page, which comes back to it.
    useEffect(() => {
        if (needsUser && signedOut) navigate(`/login?return=${encodeURIComponent(asked + location.hash)}`, true);
    }, [needsUser, signedOut, asked]);
    // The staff pages are staff's alone: anyone else is sent home.
    const notStaff = route.page === "staff" && user != null && !user.session.staff;
    useEffect(() => {
        if (notStaff) navigate("/", true);
    }, [notStaff]);
    let page;
    if (user != null && (gated || (route.page === "welcome" && needsFirst))) {
        page = (
            <Welcome
                me={user}
                back={back}
                onMade={() => {
                    setFirstMade(true);
                    me.reload();
                }}
            />
        );
    } else if (route.page === "home") {
        page = <Home realms={realms} worlds={worlds} />;
    } else if (route.page === "worlds" || route.page === "play") {
        const playRealm =
            route.page === "worlds" ? route.realm : (realms.find((r) => r.worlds.includes(route.world))?.key ?? null);
        const base = route.page === "worlds" ? `/worlds/${encodeURIComponent(route.realm)}` : `/play/${route.world}`;
        const shownRealm = realms.find((r) => r.key === playRealm);
        const madeHere = (name: string) => {
            setMade(name);
            me.reload();
        };
        // The world the play page shows, as Play picks it.
        const playWorld =
            route.page === "play" ? route.world : shownRealm ? defaultWorld(shownRealm.worlds, worlds) : null;
        page = (
            <>
                {/* One page across the realms, so a switch keeps what it has drawn until the next realm's is in. */}
                <Play
                    realm={route.page === "worlds" ? route.realm : null}
                    world={route.page === "play" ? route.world : null}
                    worlds={worlds}
                    realms={realms}
                    me={user}
                    character={user != null ? openName : null}
                    onPlay={() => {
                        const from = document.getElementById("characters")?.getBoundingClientRect();
                        if (from) setPicking({at: path.split("?")[0], from});
                    }}
                    newAccount={
                        user != null && playRealm != null ? (
                            <NewAccount
                                me={user}
                                first={!rows(user.user.accounts).some((c) => c.realm === playRealm)}
                                onMade={madeHere}
                            />
                        ) : null
                    }
                />
                {user != null && playRealm != null && (
                    <Characters
                        me={user}
                        realms={realms}
                        base={base}
                        realm={playRealm}
                        open={openName}
                        made={made ?? query.get("new")}
                        world={playWorld}
                        front={picking?.at === path.split("?")[0] ? picking.from : null}
                        onBack={() => setPicking(null)}
                        onMade={madeHere}
                    />
                )}
            </>
        );
    } else if (route.page === "hiscores") {
        page = (
            <Hiscores
                realms={realms}
                realm={route.realm}
                search={path.includes("?") ? path.slice(path.indexOf("?")) : ""}
            />
        );
    } else if (route.page === "player") {
        page = (
            <HiscorePlayer key={`${route.realm}|${route.name}`} realms={realms} realm={route.realm} name={route.name} />
        );
    } else if (route.page === "auctions") {
        page = <Auctions realms={realms} realm={route.realm} me={user} />;
    } else if (route.page === "news") {
        page = <News />;
    } else if (route.page === "info") {
        page = <InfoPageView path={route.path} />;
    } else if (route.page === "login" || (needsUser && signedOut)) {
        page = <Login realms={realms} back={route.page === "login" ? (back ?? "/characters") : asked} />;
    } else if (user == null) {
        page = <main className="hm-wait" />;
    } else if (route.page === "account") {
        page = <Account me={user} />;
    } else if (route.page === "staff" && user.session.staff) {
        page = (
            <Suspense
                fallback={
                    <StaffToCome
                        route={route.staff}
                        realms={realms}
                        worlds={worlds}
                        capabilities={user.session.capabilities}
                    />
                }
            >
                <StaffPage
                    route={route.staff}
                    me={user}
                    realms={realms}
                    search={query.size > 0 ? `?${query.toString()}` : ""}
                    worlds={worlds}
                />
            </Suspense>
        );
    } else if (route.page === "link") {
        page = <LinkApprove />;
    } else if (route.page === "bots") {
        page = (
            <Suspense fallback={<main className="hm-wait" />}>
                <Bots me={user} realms={realms} realm={route.realm} />
            </Suspense>
        );
    } else if (route.page === "bot") {
        page = (
            <Suspense fallback={<main className="hm-wait" />}>
                <BotPage
                    key={`${route.realm}\n${route.name}`}
                    me={user}
                    realms={realms}
                    realm={route.realm}
                    name={route.name}
                />
            </Suspense>
        );
    } else if (route.page === "memory") {
        const realm = route.realm ?? realms.at(0)?.key ?? null;
        page = realm ? (
            <Suspense fallback={<main className="hm-wait" />}>
                <Memory realms={realms} realm={realm} store={parseStoreParam(query.get("store"))} />
            </Suspense>
        ) : (
            <main className="hm-wait" />
        );
    } else {
        page = <main className="hm-wait" />;
    }
    if (route.page === "client" && user != null && !gated) {
        return (
            <div className="ov home client">
                <ClientPage
                    realms={realms}
                    worlds={worlds}
                    world={Number(query.get("world")) || null}
                    character={nameParam(query, "character")}
                    me={user}
                    signedOut={signedOut}
                    meSettling={me.settling}
                    reloadMe={me.reload}
                />
            </div>
        );
    }
    return (
        <div className={`ov home ${route.page}`}>
            <SiteTopBar me={user} signedOut={signedOut} tab={tab} />
            {page}
            <Footer />
            <SiteTabBar tab={tab} />
        </div>
    );
}
