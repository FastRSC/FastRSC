import {createContext, use} from "react";
import {watchBotOnSite, watchHostedOnSite, type BotWatching, type FollowState} from "../../live/mapLink";

/**
 * Where the bots pages' bots run and are watched: the website's hosted engine, its realms' map links carrying their
 * events (docs/hosted-engine.md §13), or the engine on the user's own machine, its port carrying the same events
 * (docs/self-hosted-bots.md §5.1). Their routes are the same paths on the page's own origin either way.
 */
export interface BotsSource {
    /** Realm `realm`'s `hosted` and `botStatus` events, until the answer is called. */
    watchHosted: (realm: string, listen: (data: unknown, event: "hosted" | "botStatus") => void) => () => void;
    /** Bot `name` of realm `realm`: its character's follow, and its `bot` events. */
    watchBot: (
        realm: string,
        name: string,
        listen: (state: FollowState) => void,
        bot: (event: unknown) => void,
    ) => BotWatching;
    /**
     * The engine on the user's own machine: its bots take turns without a budget, park while they wait to log in
     * again, and keep no memory the page edits, and the page has no map of their worlds nor their saves.
     */
    local: boolean;
}

export const SITE_SOURCE: BotsSource = {watchHosted: watchHostedOnSite, watchBot: watchBotOnSite, local: false};

export const BotsSourceContext = createContext<BotsSource>(SITE_SOURCE);

export const useBotsSource = (): BotsSource => use(BotsSourceContext);
