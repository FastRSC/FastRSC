import {useState} from "react";
import {Icon} from "@world3d/ui/icons";
import {ClearableInput} from "@world3d/ui/ClearableInput";
import {useOnce} from "../home/useData";
import {follow, navigate} from "../home/router";
import {search, type AccountHit, type UserHit} from "./api";
import {Failed, Head, PlayerLink} from "./common";
import {FOUND_COLS, RowsToCome} from "./toCome";

/** What matched an account, where it was not its name: the former name or the address. */
function Matched({hit}: {hit: AccountHit}) {
    if (hit.matched === "former_name") return <span className="muted">was {hit.formerName}</span>;
    if (hit.matched === "creation_ip" || hit.matched === "last_ip") {
        return <span className="num muted">{hit.ip}</span>;
    }
    return null;
}

function Where({online}: {online: AccountHit["online"]}) {
    if (!online) return <span className="muted">—</span>;
    return (
        <span className="online">
            <span className="dot" />
            {online.world}
        </span>
    );
}

function AccountRow({hit}: {hit: AccountHit}) {
    return (
        <div className="st-row st-found">
            <span className="grow">
                <PlayerLink name={hit.name} /> <Matched hit={hit} />
            </span>
            <span className="muted">{hit.groupName}</span>
            <span className="r">
                <Where online={hit.online} />
            </span>
        </div>
    );
}

function UserRow({user}: {user: UserHit}) {
    const login = user.logins.at(0);
    return (
        <div className="st-row st-found">
            <span className="grow">
                <a className="st-link" href={`/staff/u/${user.id}`} onClick={follow}>
                    {user.label}
                </a>{" "}
                {login && <span className="muted">{login.displayName || login.username}</span>}
            </span>
            <span className="muted">{user.groupName}</span>
            <span className="num muted r">{user.accounts.length}</span>
        </div>
    );
}

/** The search: accounts by name, former name and (for those who see addresses) address; users by a login's name. */
export function Search({q}: {q: string}) {
    const [typed, setTyped] = useState(q);
    const found = useOnce(() => (q ? search(q) : Promise.resolve(null)), q);
    const go = (next: string) => navigate(next ? `/staff?q=${encodeURIComponent(next)}` : "/staff", true);
    const data = found.data;
    return (
        <section className="card st-card">
            <div className="st-tools">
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
                        // The page is for this field.
                        autoFocus
                        name="q"
                        value={typed}
                        placeholder="Name, former name, login"
                        maxLength={64}
                        spellCheck={false}
                        autoComplete="off"
                        onChange={(e) => {
                            setTyped(e.target.value);
                            if (e.target.value === "" && q) go("");
                        }}
                    />
                </form>
            </div>
            {found.error != null && <Failed error={found.error} />}
            {q !== "" && data == null && found.error == null && (
                <>
                    <Head className="st-found">
                        <span>Account</span>
                        <span>Rank</span>
                        <span className="r">World</span>
                    </Head>
                    <RowsToCome cls="st-found" cols={FOUND_COLS} />
                </>
            )}
            {data && (
                <>
                    <Head className="st-found">
                        <span>Account</span>
                        <span>Rank</span>
                        <span className="r">World</span>
                    </Head>
                    {data.accounts.map((h) => (
                        <AccountRow key={`${h.accountId}-${h.matched}-${h.formerName ?? ""}`} hit={h} />
                    ))}
                    {data.accounts.length === 0 && <div className="st-empty muted">—</div>}
                    {data.users.length > 0 && (
                        <>
                            <Head className="st-found">
                                <span>User</span>
                                <span>Rank</span>
                                <span className="r">Accounts</span>
                            </Head>
                            {data.users.map((u) => (
                                <UserRow key={u.id} user={u} />
                            ))}
                        </>
                    )}
                </>
            )}
        </section>
    );
}
