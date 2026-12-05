import {useState} from "react";
import {Icon} from "@world3d/ui/icons";
import {ClearableInput} from "@world3d/ui/ClearableInput";
import type {Realm} from "../home/api";
import {RealmSwitch} from "../home/RealmSwitch";
import {follow, navigate} from "../home/router";
import {fetchCharacters, fetchLogins, type ListedCharacter, type ListedLogin} from "./api";
import {Failed, firstToCome, Head, More, PlayerLink, usePages, when} from "./common";
import {charactersHref, loginsHref} from "./logic";
import {LISTED_CHARACTER_COLS, LISTED_LOGIN_COLS, RowsToCome} from "./toCome";

/** A list's name filter: the start of a name, applied on Enter, and cleared at once. */
function NameFilter({applied, label, go}: {applied: string; label: string; go: (q: string) => void}) {
    const [typed, setTyped] = useState(applied);
    return (
        <form
            className="field st-find"
            role="search"
            onSubmit={(e) => {
                e.preventDefault();
                go(typed.trim());
            }}
        >
            <Icon name="search" />
            <ClearableInput
                name="q"
                value={typed}
                aria-label={label}
                maxLength={64}
                spellCheck={false}
                autoComplete="off"
                onChange={(e) => {
                    setTyped(e.target.value);
                    if (e.target.value === "" && applied) go("");
                }}
            />
        </form>
    );
}

/** A user by its label, a link to its page, and its handle. */
function UserCell({handle, label}: {handle: string; label: string}) {
    return (
        <span className="grow">
            <a className="st-link" href={`/staff/u/${handle}`} onClick={follow}>
                {label}
            </a>{" "}
            <span className="num muted">{handle}</span>
        </span>
    );
}

function CharacterRow({c, realm, ips}: {c: ListedCharacter; realm: string; ips: boolean}) {
    return (
        <div className={"st-row st-clist" + (ips ? " ips" : "")}>
            <span className="grow">
                <PlayerLink name={c.account} realm={realm} />
                {c.formerName != null && <span className="muted"> was {c.formerName}</span>}
            </span>
            <UserCell handle={c.user} label={c.label} />
            <span className="muted">{c.groupName}</span>
            <span className="num r">{c.combatLevel || "—"}</span>
            <span className="num muted">{when(c.createdMs)}</span>
            <span className="num muted">{c.lastLoginMs > 0 ? when(c.lastLoginMs) : "—"}</span>
            <span className="r">
                {c.online ? (
                    <span className="online">
                        <span className="dot" />
                        {c.online.world}
                    </span>
                ) : (
                    <span className="muted">—</span>
                )}
            </span>
            {ips && <span className="num muted r st-ip">{c.lastIp ?? "—"}</span>}
        </div>
    );
}

/**
 * A realm's characters, newest made first, with no search needed: the realm chosen (the first while none is), and the
 * start of an account's name or a former name narrowing them, or for those who see addresses an address; addresses for
 * those who see addresses. An account opens on its player's page in the same realm.
 */
export function Characters({
    realms,
    search,
    capabilities,
}: {
    realms: readonly Realm[];
    search: string;
    capabilities: readonly string[];
}) {
    const query = new URLSearchParams(search);
    const asked = query.get("realm");
    const realm = realms.find((r) => r.key === asked)?.key ?? realms.at(0)?.key ?? "";
    const q = query.get("q")?.trim() ?? "";
    const ips = capabilities.includes("see_private");
    const cls = "st-clist" + (ips ? " ips" : "");
    const pages = usePages(
        (cursor) => fetchCharacters({realm, q, cursor}).then((p) => ({rows: p.characters, cursor: p.cursor})),
        `${realm}\n${q}`,
    );
    return (
        <section className="card st-card">
            <div className="st-tools">
                <RealmSwitch realms={realms} shown={realm} href={(r) => charactersHref(r, q)} />
                <NameFilter
                    key={realm}
                    applied={q}
                    label="Account"
                    go={(next) => navigate(charactersHref(realm, next), true)}
                />
            </div>
            {pages.error != null && <Failed error={pages.error} />}
            <Head className={cls}>
                <span>Account</span>
                <span>User</span>
                <span>Rank</span>
                <span className="r">Combat</span>
                <span>Created</span>
                <span>Last login</span>
                <span className="r">World</span>
                {ips && <span className="r">IP</span>}
            </Head>
            {firstToCome(pages) && <RowsToCome cls={cls} cols={LISTED_CHARACTER_COLS(ips)} />}
            {pages.rows.map((c, i) => (
                // The rows only grow at their end, a page at a time, so a row's place is its key.
                <CharacterRow key={i} c={c} realm={realm} ips={ips} />
            ))}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </section>
    );
}

function LoginRow({l}: {l: ListedLogin}) {
    return (
        <div className="st-row st-llist">
            <span className="muted">{l.provider}</span>
            <span className="grow">
                {l.displayName || l.username}
                {l.displayName && l.username && <span className="muted"> {l.username}</span>}
            </span>
            <UserCell handle={l.user} label={l.label} />
            <span className="num muted">{when(l.linkedMs)}</span>
            <span className="num muted">{l.lastUsedMs > 0 ? when(l.lastUsedMs) : "—"}</span>
        </div>
    );
}

/**
 * Every user's provider logins, newest linked first, with no search needed; the start of a login's name or its user's
 * label narrowing them.
 */
export function Logins({search}: {search: string}) {
    const q = new URLSearchParams(search).get("q")?.trim() ?? "";
    const pages = usePages((cursor) => fetchLogins({q, cursor}).then((p) => ({rows: p.logins, cursor: p.cursor})), q);
    return (
        <section className="card st-card">
            <div className="st-tools">
                <NameFilter applied={q} label="Login" go={(next) => navigate(loginsHref(next), true)} />
            </div>
            {pages.error != null && <Failed error={pages.error} />}
            <Head className="st-llist">
                <span>Provider</span>
                <span>Login</span>
                <span>User</span>
                <span>Created</span>
                <span>Last used</span>
            </Head>
            {firstToCome(pages) && <RowsToCome cls="st-llist" cols={LISTED_LOGIN_COLS} />}
            {pages.rows.map((l, i) => (
                // The rows only grow at their end, a page at a time, so a row's place is its key.
                <LoginRow key={i} l={l} />
            ))}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </section>
    );
}
