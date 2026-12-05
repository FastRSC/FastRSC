import {useEffect, useRef, useState, type MouseEvent} from "react";
import {Icon} from "@world3d/ui/icons";
import {ClearableInput} from "@world3d/ui/ClearableInput";
import type {Account} from "./api";
import {ago, filterRows, rows, sameName} from "./logic";
import {num} from "./numbers";
import {plainClick} from "./router";
import {useNow} from "./useData";
import {rowKeys} from "./WorldPanel";

/**
 * The browser client's character button's panel: the user's characters in the world's realm, searched by name and in
 * the characters page's order, each a link to `href`, a plain click picks it in place; the keys are the world panel's.
 * A character is its account's name.
 */
export function CharacterPanel({
    accounts,
    realm,
    playing,
    href,
    onPick,
    onClose,
    className,
}: {
    accounts: readonly Account[];
    realm: string;
    playing: string | null;
    href: (character: string) => string;
    onPick: (character: string) => void;
    onClose: () => void;
    className?: string;
}) {
    const now = useNow(30_000);
    const [q, setQ] = useState("");
    const here = rows(accounts).filter((c) => c.realm === realm);
    const list = filterRows(here, q, false, "seen");
    const on = (account: string) => playing != null && sameName(account, playing);
    const ref = useRef<HTMLDivElement>(null);
    useEffect(() => {
        const panel = ref.current;
        (panel?.querySelector<HTMLElement>(".ch-row.on") ?? panel?.querySelector<HTMLElement>(".ch-row"))?.focus();
    }, []);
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
            <div className="cf">
                <label className="field cf-find">
                    <Icon name="search" />
                    <ClearableInput value={q} placeholder="Name" onChange={(e) => setQ(e.target.value)} />
                </label>
            </div>
            <div className="ch-thead">
                <span>Name</span>
                <span className="r">Cb</span>
                <span className="r">Total</span>
                <span className="r">Last played</span>
                <span />
            </div>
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
        </div>
    );
}
