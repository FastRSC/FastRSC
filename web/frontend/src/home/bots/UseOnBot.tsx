import {useRef, useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {fetchRealms, type Me, type Realm} from "../api";
import {PageIcon} from "../icons";
import {Picker} from "../Picker";
import {refusal} from "./Actions";
import {assignBot, compileErrors, fetchHosted, type HostedBot} from "./api";
import {botHref, botRows, type BotRow} from "./logic";
import {StatePill} from "./StatePill";
import {PopAt} from "../../ui/Popdown";

type Step =
    | {k: "idle"}
    | {k: "asking"; row: BotRow}
    | {k: "busy"; row: BotRow}
    | {k: "done"; bot: Pick<HostedBot, "realm" | "character">}
    | {k: "refused"; why: string};

/** What the button does with the character picked: its bot assigned the script, as the website's lab does. */
const assign: BotAct = {
    label: "Use on a bot",
    confirm: (name) => `Assign to ${name}`,
    act: (realm, name, entry, world) => assignBot(realm, name, entry, world),
};

/** A character's bot given `entry` on `world`; the answer names the bot. */
export interface BotAct {
    label: string;
    confirm: (name: string) => string;
    act: (realm: string, name: string, entry: string, world: number) => Promise<Pick<HostedBot, "realm" | "character">>;
}

/**
 * The lab's "Use on a bot": the user's characters by realm, each with its bot's state, in a picker with a search; the one
 * picked asked once in a panel under the button, then assigned `entry` on the world its bot runs on (else the one it is online on, else
 * its realm's first), a link to the bot's page after. Signed out, a sign-in. `does` in place of the assignment: what
 * the local lab's "Run on my machine" does.
 */
export function UseOnBot({
    entry,
    me,
    signIn,
    ready,
    does = assign,
}: {
    /** The script to assign, its path as the bots know it; null for none. */
    entry: string | null;
    /** The user; null signed out, undefined until known. */
    me: Me | null | undefined;
    signIn: string;
    /** Whether `entry` is on the account as the lab shows it. */
    ready: boolean;
    does?: BotAct;
}) {
    const [rows, setRows] = useState<BotRow[] | null>(null);
    const [realms, setRealms] = useState<readonly Realm[]>([]);
    const [step, setStep] = useState<Step>({k: "idle"});
    const atRef = useRef<HTMLSpanElement>(null);
    if (me === undefined) {
        return (
            <button type="button" className="btn bl-use" disabled>
                <PageIcon name="bot" />
                {does.label}
            </button>
        );
    }
    if (me === null) {
        return (
            <a className="btn bl-use" href={signIn}>
                <PageIcon name="bot" />
                {does.label}
            </a>
        );
    }
    const load = () => {
        void Promise.all([fetchHosted(), fetchRealms()]).then(
            ([hosted, known]) => {
                setRows(botRows(me.user.accounts, hosted.bots));
                setRealms(known);
            },
            (e: unknown) => setStep({k: "refused", why: refusal(e)}),
        );
    };
    const groups = realms.map((realm) => ({
        label: realm.name,
        items: (rows ?? []).filter((r) => r.realm === realm.key),
    }));
    const confirm = (row: BotRow) => {
        if (entry == null) return;
        const world = row.bot?.world ?? row.online ?? realms.find((r) => r.key === row.realm)?.worlds.at(0);
        if (world == null) return;
        setStep({k: "busy", row});
        does.act(row.realm, row.name, entry, world).then(
            (bot) => setStep({k: "done", bot}),
            (e: unknown) => {
                const first = compileErrors(e).at(0);
                setStep({k: "refused", why: first ? `${first.file}: ${first.message}` : refusal(e)});
            },
        );
    };
    return (
        <span className="bl-use-at" ref={atRef}>
            <PopAt
                open={step.k !== "idle"}
                onOpen={(open) => {
                    if (!open && step.k !== "busy") setStep({k: "idle"});
                }}
                anchor={atRef}
                label={does.label}
                className="bl-use-pop"
            >
                {(step.k === "asking" || step.k === "busy") && (
                    <button
                        type="button"
                        className="btn primary sm"
                        disabled={step.k === "busy"}
                        onClick={() => confirm(step.row)}
                    >
                        {step.k === "busy" ? <span className="spin" aria-hidden /> : null}
                        {does.confirm(step.row.name)}
                    </button>
                )}
                {step.k === "done" && (
                    <a className="bt-link bl-use-done" href={botHref(step.bot.realm, step.bot.character)}>
                        {step.bot.character}
                        <PageIcon name="external" size={12} />
                    </a>
                )}
                {step.k === "refused" && (
                    <span className="bt-refused bad" role="alert">
                        {step.why}
                    </span>
                )}
                <button
                    type="button"
                    className="btn ghost sm icon"
                    aria-label={step.k === "asking" ? "Cancel" : "Close"}
                    disabled={step.k === "busy"}
                    onClick={() => setStep({k: "idle"})}
                >
                    <Icon name="x" />
                </button>
            </PopAt>
            <Picker<BotRow>
                groups={groups}
                value={null}
                onPick={(row) => setStep({k: "asking", row})}
                onOpen={(open) => {
                    if (open) load();
                }}
                keyOf={(r) => r.key}
                text={(r) => r.name}
                row={(r) => (
                    <>
                        <span className="grow">{r.name}</span>
                        {r.bot && <span className="meta bt-path">{r.bot.entry}</span>}
                        <StatePill row={r} />
                    </>
                )}
                trigger={
                    <>
                        <PageIcon name="bot" />
                        {does.label}
                    </>
                }
                label={does.label}
                search="Character"
                className="bl-use"
                disabled={entry == null || !ready}
            />
        </span>
    );
}
