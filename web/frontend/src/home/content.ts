/**
 * The website's copy in one place to edit: the headline, the play page's three ways to play, the news, the small pages,
 * the name check's reasons and the footer; every word of it a placeholder.
 */

import type {SiteFacts} from "./api";

export const HEADLINE = {
    name: "FastRSC",
    tagline: "RSC botting server",
};

/** What the home page calls the one count of who is online, people and bots alike. */
export const ONLINE = "online";

/** A realm card's figures while none of its worlds is up, under a red dot. */
export const OFFLINE = "offline";

/** A card's figure not known yet. */
export const UNKNOWN = "—";

/** What the world pickers show in a full world's count's place. */
export const FULL = "Full";

/**
 * The play page's three ways to play a world: the map (to watch it now; the web client it becomes later), the browser
 * client, and the launcher, which sets up the game and bot clients itself.
 */
export const PLAY = {
    browser: {title: "Play in browser", line: "Nothing to install.", button: "Play", off: "Not on this world yet"},
    map: {title: "Map", line: "Watch the world live. Play here soon.", button: "Open map"},
    launcher: {
        title: "Launcher",
        line: "Sets up the game and bot clients for you.",
        button: (os: string) => `Download for ${os}`,
        other: "Other systems",
        /** After the systems, a link to the README's headless section: the launcher with no window, on any system. */
        headless: {name: "Headless", href: "https://github.com/FastRSC/FastRSC#headless"},
    },
};

/** The browser client's page (`/play/web`): its top bar's fullscreen button. */
export const CLIENT = {fullscreen: "Fullscreen", exitFullscreen: "Exit fullscreen"};

export interface NewsItem {
    /** The day, `YYYY-MM-DD`. */
    date: string;
    title: string;
    /** A line or two; none for a headline alone. */
    body?: string;
}

/** The news, newest first. The home page shows the first few; `/news` all of them. */
export const NEWS: NewsItem[] = [
    {date: "2026-11-30", title: "Sign in with Discord", body: "One login for every account you make."},
    {date: "2026-11-30", title: "The new website", body: "Worlds, hiscores and your characters, in one place."},
];

/** How many news items the home page shows. */
export const NEWS_ON_HOME = 3;

/** A run of a line: text, or a link out. */
export type InfoPart = string | {text: string; href: string};

/**
 * A line of a small page's section: text, text made from the site's facts as it is shown, runs of text and links, or a
 * bulleted list.
 */
export type InfoLine = string | ((site: SiteFacts) => string) | InfoPart[] | {list: string[]};

export interface InfoPage {
    title: string;
    /** Its sections: a heading, whose words are its anchor (`anchorOf`), and its lines. */
    sections: {heading: string; lines: InfoLine[]}[];
}

/** Where FastRSC's source is published. */
export const SOURCE = "https://github.com/FastRSC/FastRSC";

/** The small pages, by their path. */
export const PAGES: Record<"/faq" | "/rules", InfoPage> = {
    "/faq": {
        title: "FAQ",
        sections: [
            {heading: "Are bots allowed?", lines: ["Yes."]},
            {heading: "How many characters can I play?", lines: [(site) => `${site.onlineLimit} per realm.`]},
            {heading: "Is it free?", lines: ["Yes."]},
            {
                heading: "What custom content does Kimchi have?",
                lines: [
                    {
                        list: [
                            "1x or 2x XP rate with 30% faster in-game action speeds (skilling and fighting)",
                            "Playable with IdleRSC bots",
                            "Improved trading with bank certificates instead of old market certificates",
                            "Ability to uncert market certificates directly in bank",
                            "Auction House",
                            "Custom items, sceneries, skills, monsters, and quests",
                            "Graphical reworks",
                            "Batched skilling activities & Regular Ironman, Hardcore Ironman, and Ultimate Ironman modes available",
                            "Fatigue disabled (optional to turn off XP gain using sleep)",
                            "Global$ PM everyone chat enabled",
                        ],
                    },
                    [
                        "More on the OpenRSC wiki: ",
                        {text: "RSC Coleslaw", href: "https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw"},
                    ],
                ],
            },
            {
                heading: "Is it open source?",
                lines: [
                    [
                        "Yes, ",
                        {text: "AGPL-3.0", href: `${SOURCE}/blob/main/LICENSE`},
                        ": ",
                        {text: "github.com/FastRSC/FastRSC", href: SOURCE},
                        ".",
                    ],
                ],
            },
            {
                heading: "Thanks",
                lines: [
                    [
                        "FastRSC is built on ",
                        {text: "OpenRSC", href: "https://rsc.vet"},
                        ". Thank you to everyone behind it.",
                    ],
                ],
            },
        ],
    },
    "/rules": {
        title: "Rules",
        sections: [
            {heading: "Be decent", lines: ["No harassment, no real-world trading, no exploiting bugs."]},
            {
                heading: "Bots",
                lines: [(site) => `Welcome. You may play ${site.onlineLimit} bots concurrently in each realm.`],
            },
        ],
    },
};

/**
 * Why a name cannot be had, by the website's code for it (`/api/names`): a few words, never the name itself; any other
 * code is `other`.
 */
export const NAME_REASONS: Record<string, string> = {
    characters: "Letters, numbers and spaces only",
    length: "2 to 12 characters",
    not_allowed: "Not allowed",
    taken: "Taken",
    kept: "Kept for another account",
    other: "Not available",
    unchecked: "Could not check",
};

/** The first-character step's heading: a user who owns no account makes one before anything else of theirs. */
export const WELCOME = "Make your first character";

/** The login page's invite code step, a first sign-in's while sign-up needs one: the field, its button, a wrong code. */
export const INVITE = {field: "Invite code", submit: "Sign up", wrong: "Wrong code"};

/** A sign-up or a new character refused: the website's proxy named no public address for the browser. */
export const NO_PUBLIC_ADDRESS = "No public address";

/** The login page's button for a provider. */
export const LOG_IN_WITH = (provider: string) => `Log in with ${provider}`;

/** The footer's disclaimer, the name its link to the source. */
export const DISCLAIMER: InfoPart[] = [
    {text: "FastRSC", href: SOURCE},
    " is a fan project, not affiliated with the original RuneScape Classic nor its publisher.",
];

/**
 * The NPCs the hiscores rank kills of, in the order they are offered: rsc.vet's list (Website-Portal,
 * app/Http/HiscoresController.php:603).
 */
export const NPC_TABLES: {id: number; name: string}[] = [
    {id: 477, name: "King Black Dragon"},
    {id: 291, name: "Black Dragon"},
    {id: 290, name: "Black Demon"},
    {id: 201, name: "Red Dragon"},
    {id: 202, name: "Blue Dragon"},
    {id: 344, name: "Fire Giant"},
    {id: 254, name: "Ice Queen"},
    {id: 184, name: "Greater Demon"},
    {id: 567, name: "Salarin"},
    {id: 135, name: "Ice Giant"},
    {id: 542, name: "UndeadOne"},
    {id: 787, name: "Shadow Warrior"},
    {id: 190, name: "Chaos Dwarf"},
    {id: 158, name: "Ice Warrior"},
    {id: 584, name: "Earth Warrior"},
    {id: 295, name: "Animated Axe"},
    {id: 555, name: "Chaos Druid Warrior"},
    {id: 61, name: "Giant"},
    {id: 407, name: "Khazard Troop"},
    {id: 137, name: "Pirate"},
    {id: 199, name: "Dark Warrior"},
    {id: 270, name: "Chaos Druid"},
    {id: 70, name: "Scorpion"},
    {id: 86, name: "Warrior"},
    {id: 76, name: "Barbarian"},
    {id: 367, name: "Dungeon Rat"},
    {id: 21, name: "Mugger"},
    {id: 6, name: "Cow"},
    {id: 114, name: "Imp"},
    {id: 3, name: "Chicken"},
    {id: 409, name: "Gnome Troop"},
];
