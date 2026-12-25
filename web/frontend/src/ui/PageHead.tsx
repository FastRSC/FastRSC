import type {ReactNode} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {PageIcon, type PageIconName} from "../home/icons";
import {follow} from "../home/router";

/** A way back to the page above, by its name. */
export function BackLink({href, label}: {href: string; label: string}) {
    return (
        <a className="btn ghost icon" href={href} onClick={follow} aria-label={label}>
            <Icon name="back" />
        </a>
    );
}

/**
 * A page's head row, in one order on every page: the way back, the title with its icon, what it is of (the realm
 * switch, a realm's tag, a state), then the page's own actions at the row's end, wrapping onto a row of their own
 * together.
 */
export function PageHead({
    back,
    icon,
    title,
    titleClass,
    of,
    children,
    className,
}: {
    back?: {href: string; label: string};
    icon?: PageIconName;
    title: ReactNode;
    titleClass?: string;
    /** After the title: the realm switch, or the realm and state of what the page shows. */
    of?: ReactNode;
    /** At the row's end. */
    children?: ReactNode;
    /** The page's own, for what only it places. */
    className?: string;
}) {
    return (
        <div className={"page-head" + (className ? ` ${className}` : "")}>
            {back && <BackLink href={back.href} label={back.label} />}
            <h1 className={titleClass}>
                {icon && <PageIcon name={icon} />}
                {title}
            </h1>
            {of}
            {children != null && <div className="page-acts">{children}</div>}
        </div>
    );
}
