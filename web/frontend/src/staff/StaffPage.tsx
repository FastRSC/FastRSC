import type {Me, Realm, World} from "../home/api";
import type {StaffRoute} from "../home/router";
import {follow} from "../home/router";
import {Audit} from "./Audit";
import {Character} from "./Character";
import {Ips} from "./Ips";
import {Characters, Logins} from "./Lists";
import {Player} from "./Player";
import {WorldsStrip} from "./Worlds";

/**
 * The staff pages' own links: a realm's characters (a player's page among them), the logins, the staff rows, and the IP
 * bans and mutes for those who hold them.
 */
function StaffNav({route, capabilities}: {route: StaffRoute; capabilities: readonly string[]}) {
    const links = [
        {
            href: "/staff/characters",
            label: "Characters",
            on: ["characters", "player", "user", "character"].includes(route.view),
        },
        {href: "/staff/logins", label: "Users", on: route.view === "logins"},
        {href: "/staff/audit", label: "Audit", on: route.view === "audit"},
    ];
    if (capabilities.includes("ip_sanctions")) links.push({href: "/staff/ips", label: "IPs", on: route.view === "ips"});
    return (
        <nav className="seg links st-nav" aria-label="Staff">
            {links.map((l) => (
                <a key={l.href} href={l.href} aria-current={l.on ? "page" : undefined} onClick={follow}>
                    {l.label}
                </a>
            ))}
        </nav>
    );
}

/**
 * The staff pages (docs/staff-pages.md), under the site's top bar: their links and the worlds, then the page shown,
 * each read as the viewer's capabilities allow.
 */
export default function StaffPage({
    route,
    me,
    realms,
    search,
    worlds,
}: {
    route: StaffRoute;
    me: Me;
    realms: readonly Realm[];
    search: string;
    worlds: readonly World[] | null;
}) {
    const capabilities = me.session.capabilities;
    let page;
    switch (route.view) {
        case "player":
            page = (
                <Player
                    by={{account: route.account}}
                    realms={realms}
                    search={search}
                    capabilities={capabilities}
                    viewerRank={me.user.rank}
                    viewerUser={me.user.handle ?? null}
                />
            );
            break;
        case "user":
            page = (
                <Player
                    by={{user: route.user}}
                    realms={realms}
                    search={search}
                    capabilities={capabilities}
                    viewerRank={me.user.rank}
                    viewerUser={me.user.handle ?? null}
                />
            );
            break;
        case "character":
            page = (
                <Character
                    key={`${route.realm}/${route.name}`}
                    realm={route.realm}
                    name={route.name}
                    realms={realms}
                    capabilities={capabilities}
                />
            );
            break;
        case "characters":
            page = <Characters realms={realms} search={search} capabilities={capabilities} />;
            break;
        case "logins":
            page = <Logins search={search} capabilities={capabilities} />;
            break;
        case "audit":
            page = <Audit search={search} capabilities={capabilities} />;
            break;
        case "ips":
            page = <Ips viewerRank={me.user.rank} />;
            break;
    }
    return (
        <main className="st-page" data-staff={route.view}>
            <div className="st-head">
                <StaffNav route={route} capabilities={capabilities} />
                <span className="spacer" />
                <WorldsStrip worlds={worlds} />
            </div>
            {page}
        </main>
    );
}
