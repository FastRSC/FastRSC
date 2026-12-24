import type {ReactElement} from "react";

/** The page's own icons, drawn as the overlay's are (`@world3d/ui/icons`): a 16×16 grid, 1.5 stroke, round caps, no fill. */
export type PageIconName =
    | "play"
    | "pause"
    | "download"
    | "map"
    | "key"
    | "clock"
    | "trophy"
    | "logout"
    | "discord"
    | "bot"
    | "monitor"
    | "layers"
    | "info"
    | "code"
    | "external"
    | "book"
    | "shield"
    | "gavel"
    | "sidebar"
    | "restart";

const PATHS: Record<PageIconName, ReactElement> = {
    play: <path d="M5 3.5v9l7.5-4.5z" />,
    pause: <path d="M5.5 3.5v9M10.5 3.5v9" />,
    download: <path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" />,
    map: (
        <>
            <path d="M2 4l4-1.5 4 1.5 4-1.5v9.5l-4 1.5-4-1.5-4 1.5z" />
            <path d="M6 2.5V12M10 4v9.5" />
        </>
    ),
    key: (
        <>
            <circle cx="5" cy="10.5" r="2.5" />
            <path d="M6.8 8.7 13 2.5M11 4.5l1.5 1.5M9.5 6l1.2 1.2" />
        </>
    ),
    clock: (
        <>
            <circle cx="8" cy="8" r="5.5" />
            <path d="M8 5v3l2 1.5" />
        </>
    ),
    trophy: (
        <>
            <path d="M5 2.5h6v3.5a3 3 0 0 1-6 0z" />
            <path d="M5 4H3v1a2 2 0 0 0 2 2M11 4h2v1a2 2 0 0 1-2 2M8 9v3M5.5 13.5h5" />
        </>
    ),
    logout: <path d="M6 13.5H3.5v-11H6M10 5l3 3-3 3M13 8H6.5" />,
    info: (
        <>
            <circle cx="8" cy="8" r="5.5" />
            <path d="M8 7.5v3.5M8 5.2v.1" />
        </>
    ),
    code: <path d="M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M9 3 7 13" />,
    external: <path d="M9.5 2.5h4v4M13.5 2.5 8 8M11.5 9.5v4h-9v-9h4" />,
    book: <path d="M3 2.5h7.5a2 2 0 0 1 2 2v9H5a2 2 0 0 1-2-2zM3 11.5a2 2 0 0 1 2-2h7.5" />,
    shield: <path d="M8 2 13 4v4c0 3-2.2 5.2-5 6-2.8-.8-5-3-5-6V4z" />,
    gavel: <path d="M6.5 2 11 6.5 9.5 8 5 3.5zM8.2 6.8l5.3 5.3M2.5 13.5h6" />,
    discord: (
        <>
            <path d="M4.5 4.5c2.2-1 4.8-1 7 0l1.5 6c-1.2 1-2.4 1.5-3.5 1.8L8.8 11H7.2l-.7 1.3C5.4 12 4.2 11.5 3 10.5z" />
            <circle cx="6.2" cy="8.2" r=".6" />
            <circle cx="9.8" cy="8.2" r=".6" />
        </>
    ),
    bot: (
        <>
            <rect x="3" y="5" width="10" height="8" rx="2" />
            <path d="M8 5V2.5M6 9h0M10 9h0M1.5 8.5v2M14.5 8.5v2" />
        </>
    ),
    monitor: (
        <>
            <rect x="2" y="2.5" width="12" height="8.5" rx="1.5" />
            <path d="M6 14h4M8 11v3" />
        </>
    ),
    layers: (
        <>
            <path d="M8 2 14 5.5 8 9 2 5.5z" />
            <path d="m2 8.5 6 3.5 6-3.5" />
        </>
    ),
    sidebar: (
        <>
            <rect x="2" y="3" width="12" height="10" rx="1.5" />
            <path d="M6.5 3v10" />
        </>
    ),
    restart: (
        <>
            <path d="M3 8a5 5 0 1 0 1.5-3.5" />
            <path d="M3 2.5V5h2.5" />
        </>
    ),
};

export function PageIcon({name, size = 16}: {name: PageIconName; size?: number}) {
    return (
        <svg className="ov-i" width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
            {PATHS[name]}
        </svg>
    );
}
