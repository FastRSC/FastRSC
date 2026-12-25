import type {MouseEvent} from "react";
import type {Realm} from "./api";
import {follow, plainClick} from "./router";

/**
 * A page's realm: each realm a link to the page for it (`href`), the one shown filled. With `onPick`, a plain click picks
 * the realm in place instead.
 */
export function RealmSwitch({
    realms,
    shown,
    href,
    onPick,
    className,
}: {
    realms: readonly Pick<Realm, "key" | "name">[];
    shown: string | null;
    href: (realm: string) => string;
    onPick?: (realm: string) => void;
    className?: string;
}) {
    const click = (realm: string) =>
        onPick
            ? (e: MouseEvent<HTMLAnchorElement>) => {
                  if (!plainClick(e)) return;
                  e.preventDefault();
                  onPick(realm);
              }
            : follow;
    return (
        <div
            className={"seg links realm-switch" + (className ? ` ${className}` : "")}
            role="radiogroup"
            aria-label="Realm"
        >
            {realms.map((r) => (
                <a key={r.key} role="radio" aria-checked={r.key === shown} href={href(r.key)} onClick={click(r.key)}>
                    {r.name}
                </a>
            ))}
        </div>
    );
}
