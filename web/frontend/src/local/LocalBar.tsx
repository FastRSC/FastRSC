import {SiteBrand} from "../home/SiteBar";
import {follow} from "../home/router";

/** The local page's top bar: the bots and the lab, and the user the engine is signed in as. */
export function LocalBar({on, user, inApp}: {on: "bots" | "lab"; user: string | null; inApp: boolean}) {
    const link = (tab: "bots" | "lab", href: string, label: string) => (
        <a href={href} onClick={inApp && tab === "bots" ? follow : undefined} className={on === tab ? "on" : undefined}>
            {label}
        </a>
    );
    return (
        <header className="hm-top topbar surface">
            <div className="hm-top-in">
                <SiteBrand inApp={false} />
                <nav className="hm-nav">
                    {link("bots", "/bots", "Bots")}
                    {link("lab", "/lab/bots", "Lab")}
                </nav>
                <span className="spacer" />
                {user != null && <span className="muted">{user}</span>}
            </div>
        </header>
    );
}
