import {useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import type {Realm} from "../home/api";
import {sortClick} from "../home/logic";
import {RealmSwitch} from "../home/RealmSwitch";
import {follow, navigate} from "../home/router";
import {PhoneSort, SortHead} from "../home/SortHead";
import {fetchCharacters, fetchLogins, newLogin, type ListedCharacter, type ListedLogin} from "./api";
import {Failed, firstToCome, More, usePages, when} from "./common";
import {Problem} from "./Player";
import {
    characterColumns,
    characterHref,
    charactersHref,
    CHARACTERS_FIRST,
    LOGIN_COLUMNS,
    LOGINS_FIRST,
    loginsHref,
    readSort,
} from "./logic";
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
                <a className="st-link" href={characterHref(realm, c.account)} onClick={follow}>
                    {c.account}
                </a>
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
                    <span className="num muted">{c.lastWorld ?? "—"}</span>
                )}
            </span>
            {ips && <span className="num muted r st-ip">{c.lastIp ?? "—"}</span>}
        </div>
    );
}

/**
 * A realm's characters, newest made first until a heading sorts them (`?sort=`, `?desc=`), with no search needed: the
 * realm chosen (the first while none is), and the start of an account's name or a former name narrowing them, or for
 * those who see addresses an address, and Online (`?online=1`) those online now alone; addresses for those who see
 * addresses; the world an offline character was last on, muted. An account opens its character's page, a user its
 * player's.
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
    const online = query.get("online") === "1";
    const ips = capabilities.includes("see_private");
    const cls = "st-clist" + (ips ? " ips" : "");
    const columns = characterColumns(ips);
    const sort = readSort(search, columns, CHARACTERS_FIRST);
    const sortTo = (next: typeof sort) => navigate(charactersHref(realm, q, next, online), true);
    const pages = usePages(
        (cursor) =>
            fetchCharacters({realm, q, online, sort, cursor}).then((p) => ({rows: p.characters, cursor: p.cursor})),
        `${realm}\n${q}\n${online}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <section className="card st-card">
            <div className="st-tools">
                <RealmSwitch realms={realms} shown={realm} href={(r) => charactersHref(r, q, sort, online)} />
                <NameFilter
                    key={realm}
                    applied={q}
                    label="Account"
                    go={(next) => navigate(charactersHref(realm, next, sort, online), true)}
                />
                <button
                    type="button"
                    className={"btn cf-online" + (online ? " on" : "")}
                    aria-pressed={online}
                    onClick={() => navigate(charactersHref(realm, q, sort, !online), true)}
                >
                    <span className="dot" />
                    Online
                </button>
                <PhoneSort columns={columns} sort={sort} onSort={sortTo} />
            </div>
            {pages.error != null && <Failed error={pages.error} />}
            <SortHead
                className={`st-thead ${cls}`}
                columns={columns}
                sort={sort}
                rest={0}
                onSort={(c) => sortTo(sortClick(sort, c.key, c.desc ?? false))}
            />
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
            <UserCell handle={l.user} label={l.label} />
            <span className="grow">
                {l.test ? <span className="st-test">test</span> : l.displayName || l.username}
                {l.displayName && l.username && <span className="muted"> {l.username}</span>}
            </span>
            <span className="muted">{l.provider}</span>
            <span className="num muted">{when(l.linkedMs)}</span>
            <span className="num muted">{l.lastUsedMs > 0 ? when(l.lastUsedMs) : "—"}</span>
        </div>
    );
}

/** New login: a test login named as typed, its page shown once made. */
function NewLogin() {
    const [name, setName] = useState("");
    const [state, setState] = useState<{busy: boolean; error: unknown}>({busy: false, error: null});
    return (
        <form
            className="st-new"
            onSubmit={(e) => {
                e.preventDefault();
                setState({busy: true, error: null});
                newLogin(name.trim()).then(
                    (made) => navigate(`/staff/u/${made.user}`),
                    (err: unknown) => setState({busy: false, error: err}),
                );
            }}
        >
            <label className="field">
                <input
                    name="name"
                    value={name}
                    aria-label="Name"
                    maxLength={64}
                    spellCheck={false}
                    autoComplete="off"
                    onChange={(e) => setName(e.target.value)}
                />
            </label>
            <button type="submit" className="btn sm" disabled={state.busy || name.trim() === ""}>
                New login
            </button>
            <Problem error={state.error} />
        </form>
    );
}

/**
 * Every user's provider logins and every test login, newest linked or made first until a heading sorts them (`?sort=`,
 * `?desc=`), with no search needed; the start of a login's name or its user's label narrowing them. New login for those
 * who manage users.
 */
export function Logins({search, capabilities}: {search: string; capabilities: readonly string[]}) {
    const q = new URLSearchParams(search).get("q")?.trim() ?? "";
    const sort = readSort(search, LOGIN_COLUMNS, LOGINS_FIRST);
    const sortTo = (next: typeof sort) => navigate(loginsHref(q, next), true);
    const pages = usePages(
        (cursor) => fetchLogins({q, sort, cursor}).then((p) => ({rows: p.logins, cursor: p.cursor})),
        `${q}\n${sort.by}\n${sort.desc}`,
    );
    return (
        <section className="card st-card">
            <div className="st-tools">
                <NameFilter applied={q} label="Login" go={(next) => navigate(loginsHref(next, sort), true)} />
                <PhoneSort columns={LOGIN_COLUMNS} sort={sort} onSort={sortTo} />
                {capabilities.includes("users") && <NewLogin />}
            </div>
            {pages.error != null && <Failed error={pages.error} />}
            <SortHead
                className="st-thead st-llist"
                columns={LOGIN_COLUMNS}
                sort={sort}
                rest={0}
                onSort={(c) => sortTo(sortClick(sort, c.key, c.desc ?? false))}
            />
            {firstToCome(pages) && <RowsToCome cls="st-llist" cols={LISTED_LOGIN_COLS} />}
            {pages.rows.map((l, i) => (
                // The rows only grow at their end, a page at a time, so a row's place is its key.
                <LoginRow key={i} l={l} />
            ))}
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </section>
    );
}
