import type {ReactNode} from "react";
import type {Me, SiteFacts} from "./api";
import {useSite} from "./boot";
import {HEADLINE} from "./content";
import {PageIcon, type PageIconName} from "./icons";
import {LOGO} from "./logo";
import {follow} from "./router";
import {Sk} from "./Skeleton";
import "./sitebar.css";

/** Which of the site's pages is shown: one of the top bar's, the user's own ("me"), the staff pages, or none of them. */
export type SiteTab = "play" | "map" | "bots" | "rules" | "hiscores" | "auctions" | "faq" | "me" | "staff" | null;

interface NavTab {
    tab: Exclude<SiteTab, "me" | "staff" | null>;
    href: string;
    label: string;
    icon: PageIconName;
}

/** The top bar's pages, in its order; the phone's tab bar has the same. */
const NAV: NavTab[] = [
    {tab: "play", href: "/worlds", label: "Play", icon: "play"},
    {tab: "map", href: "/map", label: "Map", icon: "map"},
    {tab: "bots", href: "/bots", label: "Bots", icon: "bot"},
    {tab: "rules", href: "/rules", label: "Rules", icon: "book"},
    {tab: "hiscores", href: "/hiscores", label: "Hiscores", icon: "trophy"},
    {tab: "auctions", href: "/auctions", label: "Auctions", icon: "gavel"},
    {tab: "faq", href: "/faq", label: "FAQ", icon: "info"},
];

/** The bar's pages: the auction house's while a realm of the site has one. */
function useNav(): NavTab[] {
    const site = useSite();
    const auctions = site?.realms.some((r) => r.auctionHouse) ?? false;
    return auctions ? NAV : NAV.filter((n) => n.tab !== "auctions");
}

/** The site's pages that are apps of their own, loaded rather than followed within the home page's. */
const OWN_APPS = new Set(["/map", "/lab/bots"]);

/**
 * A link to one of the site's pages: within the home page's app (`inApp`) followed without a reload, the map's and the
 * lab's pages and any link from theirs loaded.
 */
function navClick(inApp: boolean, href: string) {
    return inApp && !OWN_APPS.has(href) ? follow : undefined;
}

/** The site's name, home: its wordmark. */
export function SiteBrand({inApp}: {inApp: boolean}) {
    return (
        <a className="brand site-brand" href="/" onClick={inApp ? follow : undefined}>
            <svg className="site-logo" viewBox={LOGO.viewBox} role="img" aria-label={HEADLINE.name}>
                <path className="site-logo-fast" d={LOGO.fast} />
                <path className="site-logo-rsc" d={LOGO.rsc} />
            </svg>
        </a>
    );
}

/** The top bar's links to the site's pages, the one shown marked. */
export function SiteNav({tab, inApp}: {tab: SiteTab; inApp: boolean}) {
    const nav = useNav();
    return (
        <nav className="hm-nav">
            {nav.map((n) => (
                <a
                    key={n.tab}
                    href={n.href}
                    onClick={navClick(inApp, n.href)}
                    className={tab === n.tab ? "on" : undefined}
                >
                    {n.label}
                </a>
            ))}
        </nav>
    );
}

/**
 * The signed-in user, a link to their account page: their initial and name. `tag` goes after the name (the map's Staff
 * pill), and `control` names the link for the map's checks (`data-control`).
 */
export function UserLink({
    name,
    on,
    inApp,
    tag,
    control,
}: {
    name: string;
    on: boolean;
    inApp: boolean;
    tag?: ReactNode;
    control?: string;
}) {
    return (
        <a
            className={"btn ghost user-chip hm-user" + (on ? " on" : "")}
            href="/account"
            data-control={control}
            aria-current={on ? "page" : undefined}
            onClick={inApp ? follow : undefined}
        >
            <span className="avatar">{(name.slice(0, 1) || "?").toUpperCase()}</span>
            <span className="hm-me">{name}</span>
            {tag}
        </a>
    );
}

/** The staff pages, for a user whose session holds a staff capability. */
export function StaffLink({on, inApp}: {on: boolean; inApp: boolean}) {
    return (
        <a
            className={"btn ghost hm-staff" + (on ? " on" : "")}
            href="/staff"
            aria-current={on ? "page" : undefined}
            onClick={inApp ? follow : undefined}
        >
            <PageIcon name="shield" />
            <span className="hm-staff-label">Staff</span>
        </a>
    );
}

/** The name the user goes by: their provider's display name, else its username, else the user's label. */
function nameOf(me: Me): string {
    const login = me.user.logins.at(0);
    return [login?.displayName, login?.username, me.user.label].find((s) => s) ?? "?";
}

/**
 * The top bar's end: the user's link to their account, "Log in" once known that no one is signed in, and while neither is
 * known a block of the button's size, so the bar never shows "Log in" to a user who is.
 */
export function SiteUser({me, signedOut, on, inApp}: {me: Me | null; signedOut: boolean; on: boolean; inApp: boolean}) {
    const site = useSite();
    if (me) return <UserLink name={nameOf(me)} on={on} inApp={inApp} />;
    if (!signedOut) return <Sk className="sk-btn hm-user-wait" />;
    const href = loginHref(site);
    return (
        <a className="btn hm-login" href={href} onClick={inApp && href === "/login" ? follow : undefined}>
            <PageIcon name="discord" />
            Log in
        </a>
    );
}

/**
 * Where Log in goes: straight to the provider's sign-in, back to this page after, while the website offers one alone;
 * else the sign-in page.
 */
export function loginHref(site: SiteFacts | null): string {
    const only = site?.providers.length === 1 ? site.providers[0] : null;
    return only ? `${only.start}?return=${encodeURIComponent(location.pathname + location.search)}` : "/login";
}

/**
 * The site's top bar on the home page's pages: its background the page's width, its brand, links and user lined up with
 * the page's content. `children` go after the links.
 */
export function SiteTopBar({
    me,
    signedOut,
    tab,
    children,
}: {
    me: Me | null;
    signedOut: boolean;
    tab: SiteTab;
    children?: ReactNode;
}) {
    return (
        <header className="hm-top topbar surface">
            <div className="hm-top-in">
                <SiteBrand inApp />
                <SiteNav tab={tab} inApp />
                {children}
                <span className="spacer" />
                {me?.session.staff && <StaffLink on={tab === "staff"} inApp />}
                <SiteUser me={me} signedOut={signedOut} on={tab === "me"} inApp />
            </div>
        </header>
    );
}

/** A phone's tab bar: the top bar's pages at the foot of the screen. */
export function SiteTabBar({tab, inApp = true}: {tab: SiteTab; inApp?: boolean}) {
    const nav = useNav();
    return (
        <nav className="hm-tabs surface">
            {nav.map((n) => (
                <a
                    key={n.tab}
                    href={n.href}
                    onClick={navClick(inApp, n.href)}
                    className={tab === n.tab ? "on" : undefined}
                >
                    <PageIcon name={n.icon} size={20} />
                    <span>{n.label}</span>
                </a>
            ))}
        </nav>
    );
}
