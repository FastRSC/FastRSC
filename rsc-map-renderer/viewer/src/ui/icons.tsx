import type {ReactElement} from "react";

/** The names of the overlay's icons. */
export type IconName =
    | "search"
    | "chev"
    | "back"
    | "up"
    | "x"
    | "plus"
    | "minus"
    | "layers"
    | "user"
    | "users"
    | "info"
    | "copy"
    | "follow"
    | "link"
    | "check"
    | "npc"
    | "pin"
    | "cube"
    | "eye"
    | "alert"
    | "chat";

// The overlay's icons: a 16×16 grid, 1.5 stroke, round caps and joins, in the current colour, no fill.
const PATHS: Record<IconName, ReactElement> = {
    search: (
        <>
            <circle cx="7" cy="7" r="4.5" />
            <path d="M10.5 10.5 14 14" />
        </>
    ),
    chev: <path d="m4 6 4 4 4-4" />,
    up: <path d="m4 10 4-4 4 4" />,
    back: <path d="m10 4-4 4 4 4" />,
    x: <path d="m4 4 8 8M12 4l-8 8" />,
    plus: <path d="M8 3v10M3 8h10" />,
    minus: <path d="M3 8h10" />,
    layers: (
        <>
            <path d="M8 2 14 5.5 8 9 2 5.5z" />
            <path d="m2 8.5 6 3.5 6-3.5" />
            <path d="m2 11.2 6 3.3 6-3.3" />
        </>
    ),
    user: (
        <>
            <circle cx="8" cy="5.5" r="2.5" />
            <path d="M3 13.5c.8-2.5 2.8-3.5 5-3.5s4.2 1 5 3.5" />
        </>
    ),
    users: (
        <>
            <circle cx="6" cy="5.5" r="2.25" />
            <path d="M1.5 13.5c.7-2.3 2.4-3.3 4.5-3.3s3.8 1 4.5 3.3" />
            <path d="M10.3 3.4a2.25 2.25 0 0 1 0 4.2M12 10.6c1.2.5 2 1.4 2.5 2.9" />
        </>
    ),
    info: (
        <>
            <circle cx="8" cy="8" r="6" />
            <path d="M8 7.5V11M8 5h0" />
        </>
    ),
    copy: (
        <>
            <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.5" />
            <path d="M3 10.5v-6A1.5 1.5 0 0 1 4.5 3h6" />
        </>
    ),
    follow: (
        <>
            <circle cx="8" cy="8" r="2.5" />
            <path d="M8 1.5v2.5M8 12v2.5M1.5 8H4M12 8h2.5" />
        </>
    ),
    link: (
        <>
            <path d="M6.5 9.5 9.5 6.5" />
            <path d="M7 4.5 8.3 3.2a2.6 2.6 0 0 1 3.7 3.7L10.8 8.2M5.2 7.8 4 9a2.6 2.6 0 0 0 3.7 3.7L9 11.5" />
        </>
    ),
    check: <path d="m3.5 8.5 3 3 6-7" />,
    npc: (
        <>
            <circle cx="8" cy="4.8" r="2.3" />
            <path d="M4 14v-2.5A3 3 0 0 1 7 8.5h2a3 3 0 0 1 3 3V14" />
        </>
    ),
    pin: (
        <>
            <path d="M8 14s4.5-4.2 4.5-7.5a4.5 4.5 0 0 0-9 0C3.5 9.8 8 14 8 14z" />
            <circle cx="8" cy="6.5" r="1.5" />
        </>
    ),
    cube: (
        <>
            <path d="M8 2 13.5 5v6L8 14 2.5 11V5z" />
            <path d="M2.5 5 8 8l5.5-3M8 8v6" />
        </>
    ),
    eye: (
        <>
            <path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z" />
            <circle cx="8" cy="8" r="2" />
        </>
    ),
    alert: (
        <>
            <path d="M8 2.5 14 13H2z" />
            <path d="M8 6.5v3M8 11.3h0" />
        </>
    ),
    chat: <path d="M3 3.5h10v7H7l-3 2.5v-2.5H3z" />,
};

/** One of the overlay's icons, drawn in the current text colour; decorative, so hidden from assistive technology. */
export function Icon({name, size = 16}: {name: IconName; size?: number}) {
    return (
        <svg className="ov-i" width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
            {PATHS[name]}
        </svg>
    );
}
