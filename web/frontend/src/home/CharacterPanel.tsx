import {useEffect, useRef, useState, type MouseEvent} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import type {Me} from "./api";
import {NewAccount} from "./Characters";
import {
    CHARACTERS_EVERY_MS,
    CHARACTERS_FIRST,
    CHARACTER_COLUMNS,
    ago,
    filterRows,
    rows,
    sameName,
    sortClick,
    type CharSort,
    type Sort,
} from "./logic";
import {num} from "./numbers";
import {plainClick} from "./router";
import {SortHead} from "./SortHead";
import {useNow} from "./useData";
import {rowKeys} from "./WorldPanel";

/**
 * The browser client's character button's panel: the user's characters in the world's realm, searched by name and
 * sorted by the characters page's headings (by name to start), each row a link to `href`, a plain click picks it in
 * place; the keys are the world panel's. A new account after the rows, which is picked once made (`onMade`), or first,
 * lit and focused while the realm has no character of the user's.
 * A character is its account's name.
 */
export function CharacterPanel({
    me,
    realm,
    playing,
    href,
    onPick,
    onMade,
    onClose,
    className,
}: {
    me: Me;
    realm: string;
    playing: string | null;
    href: (character: string) => string;
    onPick: (character: string) => void;
    onMade: (account: string) => void;
    onClose: () => void;
    className?: string;
}) {
    const now = useNow(CHARACTERS_EVERY_MS);
    const [q, setQ] = useState("");
    const [sort, setSort] = useState<Sort<CharSort>>(CHARACTERS_FIRST);
    const here = rows(me.user.accounts).filter((c) => c.realm === realm);
    const list = filterRows(here, q, false, sort);
    const on = (account: string) => playing != null && sameName(account, playing);
    const ref = useRef<HTMLDivElement>(null);
    useEffect(() => {
        const panel = ref.current;
        (panel?.querySelector<HTMLElement>(".ch-row.on") ?? panel?.querySelector<HTMLElement>(".ch-row"))?.focus();
    }, []);
    const newAccount = <NewAccount me={me} first={here.length === 0} onMade={onMade} />;
    const click = (name: string) => (e: MouseEvent<HTMLAnchorElement>) => {
        if (!plainClick(e)) return;
        e.preventDefault();
        onPick(name);
    };
    return (
        <div
            className={"panel surface char-panel" + (className ? ` ${className}` : "")}
            role="dialog"
            aria-label="Characters"
            data-control="characters"
            ref={ref}
            onKeyDown={rowKeys(".ch-row", onClose)}
        >
            {here.length === 0 && newAccount}
            <div className="cf">
                <label className="field cf-find">
                    <Icon name="search" />
                    <ClearableInput value={q} placeholder="Name" onChange={(e) => setQ(e.target.value)} />
                </label>
            </div>
            <SortHead
                className="ch-thead"
                columns={CHARACTER_COLUMNS}
                sort={sort}
                onSort={(c) => setSort((x) => sortClick(x, c.key, c.desc ?? false))}
            />
            <div className="ch-rows">
                {list.map((c) => (
                    <a
                        key={c.key}
                        className={"ch-row" + (on(c.account) ? " on" : "")}
                        aria-current={on(c.account) ? "page" : undefined}
                        href={href(c.account)}
                        onClick={click(c.account)}
                    >
                        <span className="ch-name">{c.account}</span>
                        <span className="num r">{c.combatLevel}</span>
                        <span className="num r">{num(c.totalLevel)}</span>
                        <span className="r">
                            {c.online ? (
                                <span className="online">
                                    <span className="dot" />
                                    <span className="num">W{c.online.world}</span>
                                </span>
                            ) : (
                                <span className="muted num">{ago(c.lastSeenMs, now)}</span>
                            )}
                        </span>
                        <Icon name="chev" />
                    </a>
                ))}
            </div>
            <div className="ch-foot num">
                {list.length} / {here.length}
            </div>
            {here.length > 0 && newAccount}
        </div>
    );
}
