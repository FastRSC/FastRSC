import {useEffect, useLayoutEffect, useRef, useState, type CSSProperties} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import type {Me, Realm, World} from "./api";
import {CLIENT, FULL} from "./content";
import {CharacterPanel} from "./CharacterPanel";
import {playAs, playHref, rows, sameName} from "./logic";
import {navigate} from "./router";
import {Sk, SkFill} from "./Skeleton";
import {SiteBrand, SiteNav, SiteTabBar, SiteUser, StaffLink} from "./SiteBar";
import {WorldPanel} from "./WorldPanel";

/**
 * The browser client's page (`/play/web?world=<n>`): the site's top bar as the map has it, its world button and panel
 * after the links, then the character button and panel, a fullscreen button before the user's, and the client in a
 * frame filling the rest (`/play/web/frame?world=<n>`).
 * Without a world the world panel is open to pick one. The frame logs the signed-in user's client in as a character of
 * theirs with a login token: `&character=<account name>`, the account's character in the world's realm, kept across a
 * pick, else the one playAs picks in the world's realm; a user with none there, by the latest answer asked for, is sent
 * to the realm's page (`/worlds/<realm>`), where a character is made. The frame is not drawn until the user is known,
 * nor while a character asked for is still to come in the user's answer (an account just made, as the character panel
 * makes one), so its first load already names the character. The site's links load their
 * pages afresh, so leaving the page while a character plays asks first (the frame's `beforeunload`). The page's title is
 * the world's, `World <n>`, and while the client has a character logged in (its `rscPlaying` message) `<name> - World
 * <n>`, the name as the game shows it.
 */
export function ClientPage({
    realms,
    worlds,
    world,
    character,
    me,
    signedOut,
    meSettling,
    reloadMe,
}: {
    realms: Realm[];
    worlds: World[] | null;
    world: number | null;
    character: string | null;
    me: Me | null;
    signedOut: boolean;
    /** The user asked for again, the answer still to come: a character just made may be in it. */
    meSettling: boolean;
    /** Asks for the user again: the characters' panel shows who is online as it opens. */
    reloadMe: () => void;
}) {
    const [open, setOpen] = useState<"worlds" | "characters" | null>(world == null ? "worlds" : null);
    const w = worlds?.find((x) => x.world === world) ?? null;
    const realm = realms.find((r) => world != null && r.worlds.includes(world)) ?? null;
    const playing = realm && me ? playAs(me.user.accounts, realm.key, character) : character;
    const as = playing != null ? `&character=${encodeURIComponent(playing)}` : "";
    const hrefOf = (n: number) => `/play/web?world=${n}${as}`;
    const played =
        realm && me && playing != null
            ? rows(me.user.accounts).find((c) => c.realm === realm.key && sameName(c.account, playing))
            : null;
    // A signed-in user with no character in the world's realm plays nothing here: their realm's page, where one is made;
    // while the user is asked for again (their first character just made), the stage waits for the answer instead.
    const none = realm != null && me != null && playing == null;
    const noCharacter = none && !meSettling;
    // A character asked for that the user's answer lacks while it is asked again (an account just made): the stage waits
    // for the answer rather than log in another.
    const awaited =
        meSettling &&
        realm != null &&
        me != null &&
        character != null &&
        !rows(me.user.accounts).some((c) => c.realm === realm.key && sameName(c.account, character));
    useEffect(() => {
        if (noCharacter) navigate(`/worlds/${encodeURIComponent(realm.key)}`, true);
    }, [noCharacter, realm]);
    const [full, setFull] = useState(false);
    // The frame whose page has loaded, by its key: until then the stage is still to come.
    const [frameIn, setFrameIn] = useState<string | null>(null);
    const frameKey = `${world}:${playing}`;
    // A panel open when the frame loads keeps the focus it gave its row.
    const openRef = useRef(open);
    useEffect(() => {
        openRef.current = open;
    });
    const stageRef = useRef<HTMLDivElement>(null);
    const frameRef = useRef<HTMLIFrameElement>(null);
    const worldRef = useRef<HTMLButtonElement>(null);
    const characterRef = useRef<HTMLButtonElement>(null);
    // A panel opens under its button: its left edge the button's, from the stage's.
    const [panelLeft, setPanelLeft] = useState<number | null>(null);
    useLayoutEffect(() => {
        if (open == null) return;
        const place = () => {
            const b = (open === "worlds" ? worldRef : characterRef).current?.getBoundingClientRect();
            const s = stageRef.current?.getBoundingClientRect();
            setPanelLeft(b && s ? b.left - s.left : null);
        };
        place();
        window.addEventListener("resize", place);
        return () => window.removeEventListener("resize", place);
    }, [open]);
    useEffect(() => {
        const changed = () => {
            setFull(document.fullscreenElement != null);
            frameRef.current?.focus();
        };
        document.addEventListener("fullscreenchange", changed);
        return () => document.removeEventListener("fullscreenchange", changed);
    }, []);
    // Who the frame's client has logged in, by the frame's key: its name as the game shows it, "" for none.
    const [inGame, setInGame] = useState<{key: string; name: string} | null>(null);
    useEffect(() => {
        const heard = (e: MessageEvent) => {
            const name: unknown = (e.data as {rscPlaying?: unknown} | null)?.rscPlaying;
            if (e.origin !== location.origin || e.source !== frameRef.current?.contentWindow) return;
            if (typeof name === "string") setInGame({key: frameKey, name});
        };
        window.addEventListener("message", heard);
        return () => window.removeEventListener("message", heard);
    }, [frameKey]);
    const playingName = inGame?.key === frameKey ? inGame.name : "";
    useEffect(() => {
        if (world == null) return;
        const was = document.title;
        document.title = playingName !== "" ? `${playingName} - World ${world}` : `World ${world}`;
        return () => {
            document.title = was;
        };
    }, [world, playingName]);
    const pick = (n: number) => {
        setOpen(null);
        navigate(hrefOf(n), true);
    };
    const pickCharacter = (name: string) => {
        setOpen(null);
        navigate(playHref(world, name), true);
    };
    return (
        <div className="cl-page">
            <header className="topbar surface cl-top">
                <SiteBrand inApp={false} />
                <SiteNav tab="play" inApp={false} />
                <button
                    ref={worldRef}
                    type="button"
                    className={"btn world-btn" + (open === "worlds" ? " open" : "")}
                    aria-haspopup="dialog"
                    aria-expanded={open === "worlds"}
                    data-control="world-button"
                    onClick={() => setOpen(open === "worlds" ? null : "worlds")}
                >
                    <span className={w && !w.live ? "dot off" : "dot"} aria-hidden="true" />
                    <b>{world != null ? `World ${world}` : "World"}</b>
                    {realm && <span className="realm">{realm.name}</span>}
                    <span className="count">
                        {worlds == null ? (
                            <Sk w="3ch" />
                        ) : w?.live && w.players != null ? (
                            w.full ? (
                                FULL
                            ) : (
                                w.players
                            )
                        ) : (
                            ""
                        )}
                    </span>
                    <Icon name="chev" />
                </button>
                {played && (
                    <button
                        ref={characterRef}
                        type="button"
                        className={"btn world-btn character-btn" + (open === "characters" ? " open" : "")}
                        aria-haspopup="dialog"
                        aria-expanded={open === "characters"}
                        data-control="character-button"
                        onClick={() => {
                            if (open !== "characters") reloadMe();
                            setOpen(open === "characters" ? null : "characters");
                        }}
                    >
                        <b>{played.account}</b>
                        <Icon name="chev" />
                    </button>
                )}
                <span className="spacer" />
                {document.fullscreenEnabled && world != null && (
                    <button
                        type="button"
                        className="btn"
                        onClick={() => {
                            if (document.fullscreenElement) void document.exitFullscreen();
                            else stageRef.current?.requestFullscreen().catch(() => undefined);
                        }}
                    >
                        {full ? CLIENT.exitFullscreen : CLIENT.fullscreen}
                    </button>
                )}
                {me?.session.staff && <StaffLink on={false} inApp={false} />}
                <SiteUser me={me} signedOut={signedOut} on={false} inApp={false} />
            </header>
            <div
                className="cl-stage"
                ref={stageRef}
                style={panelLeft != null ? ({"--cl-panel-left": `${panelLeft}px`} as CSSProperties) : undefined}
            >
                {world != null && me != null && !none && !awaited && (
                    // eslint-disable-next-line @eslint-react/dom-no-missing-iframe-sandbox -- the client is this origin's own page, framed by it alone
                    <iframe
                        key={frameKey}
                        ref={frameRef}
                        aria-label={`World ${world}`}
                        allow="fullscreen; autoplay"
                        src={`/play/web/frame?world=${world}${as}`}
                        onLoad={(e) => {
                            setFrameIn(frameKey);
                            if (openRef.current == null) e.currentTarget.focus();
                        }}
                    />
                )}
                {world != null && me != null && !noCharacter && (awaited || frameIn !== frameKey) && <SkFill />}
                {open === "worlds" && (
                    <WorldPanel
                        className="cl-worlds"
                        realms={realms}
                        worlds={worlds?.filter((x) => x.browser) ?? null}
                        watching={world}
                        href={hrefOf}
                        onPick={pick}
                        onClose={() => setOpen(world == null ? "worlds" : null)}
                    />
                )}
                {open === "characters" && me && realm && (
                    <CharacterPanel
                        className="cl-characters"
                        me={me}
                        realm={realm.key}
                        playing={playing}
                        href={(name) => playHref(world, name)}
                        onPick={pickCharacter}
                        onMade={(name) => {
                            reloadMe();
                            pickCharacter(name);
                        }}
                        onClose={() => setOpen(null)}
                    />
                )}
            </div>
            <SiteTabBar tab="play" inApp={false} />
        </div>
    );
}
