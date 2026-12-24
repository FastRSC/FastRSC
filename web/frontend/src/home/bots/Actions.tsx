import {useEffect, useId, useState} from "react";
import {Tooltip} from "@rsc-map-renderer/world3d";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {ApiError, json, type Realm} from "../api";
import {PageIcon} from "../icons";
import {Picker} from "../Picker";
import {
    assignBot,
    compileErrors,
    removeBot,
    startBot,
    stopBot,
    type CompileError,
    type HostedBot,
    type ScriptFile,
} from "./api";
import {EXAMPLE_PATHS, exampleText, isExamplePath} from "./examples";
import {labHref, lineCol, scriptChoices, type ScriptChoice} from "./logic";

/** An action's refusal in the website's words; the online limit's with its numbers. */
export function refusal(e: unknown): string {
    if (e instanceof ApiError) return e.status === 0 ? "No answer: try again" : e.message;
    return String(e);
}

/** A compile error's place, `file:line:col`, once its file's text is read. */
function useErrorPlaces(errors: readonly CompileError[]): ReadonlyMap<CompileError, string> {
    const [places, setPlaces] = useState<ReadonlyMap<CompileError, string>>(() => new Map());
    useEffect(() => {
        if (errors.length === 0) return;
        let alive = true;
        const files = [...new Set(errors.map((e) => e.file))];
        void Promise.all(
            files.map((f) =>
                json<{text: string}>(`/api/me/scripts/file?path=${encodeURIComponent(f)}`).then(
                    (t) => [f, t.text] as const,
                    () => [f, null] as const,
                ),
            ),
        ).then((texts) => {
            if (!alive) return;
            const byFile = new Map(texts);
            const out = new Map<CompileError, string>();
            for (const e of errors) {
                const text = byFile.get(e.file);
                if (text == null) continue;
                const {line, col} = lineCol(text, e.at);
                out.set(e, `${e.file}:${line}:${col}`);
            }
            setPlaces(out);
        });
        return () => {
            alive = false;
        };
    }, [errors]);
    return places;
}

/** `entry` assigned to `name`'s bot of `realm` on `world`: an example's with its text, as the lab shows it. */
export async function assign(realm: string, name: string, entry: string, world: number) {
    const text = isExamplePath(entry) ? await exampleText(entry) : undefined;
    return assignBot(realm, name, entry, world, text);
}

/**
 * A bot's script and world picked and assigned: the user's scripts, then the lab's examples, in a picker with a search
 * (`initialEntry` first chosen), and the realm's worlds; a script that does not compile lists its errors in the
 * compiler's words, each a link to its file in the lab.
 */
export function AssignForm({
    realm,
    name,
    files,
    initialEntry,
    initialWorld,
    onDone,
}: {
    realm: Realm;
    name: string;
    files: readonly ScriptFile[] | null;
    initialEntry: string | null;
    initialWorld: number | null;
    onDone: (bot: HostedBot) => void;
}) {
    const id = useId();
    const groups = scriptChoices(files, EXAMPLE_PATHS);
    const choices = groups.flatMap((g) => g.items);
    const [entry, setEntry] = useState(initialEntry ?? "");
    const shownEntry = entry !== "" ? entry : (choices.at(0)?.path ?? "");
    const chosen = choices.find((c) => c.path === shownEntry) ?? null;
    const [world, setWorld] = useState(initialWorld ?? realm.worlds.at(0) ?? 0);
    const [busy, setBusy] = useState(false);
    const [errors, setErrors] = useState<CompileError[]>([]);
    const [why, setWhy] = useState("");
    const places = useErrorPlaces(errors);
    const unknownEntry = initialEntry != null && files != null && !choices.some((c) => c.path === initialEntry);
    const submit = () => {
        if (busy || shownEntry === "") return;
        setBusy(true);
        setErrors([]);
        setWhy("");
        assign(realm.key, name, shownEntry, world).then(
            (b) => {
                setBusy(false);
                onDone(b);
            },
            (e: unknown) => {
                setBusy(false);
                const list = compileErrors(e);
                setErrors(list);
                setWhy(list.length > 0 ? "" : refusal(e));
            },
        );
    };
    return (
        <form
            className="bt-assign"
            onSubmit={(e) => {
                e.preventDefault();
                submit();
            }}
        >
            <div className="bt-assign-row">
                <Picker<ScriptChoice>
                    groups={groups}
                    value={chosen}
                    onPick={(c) => setEntry(c.path)}
                    keyOf={(c) => c.path}
                    text={(c) => c.path}
                    row={(c) => (
                        <>
                            <span className="grow bt-path">{c.path}</span>
                            {c.stuck !== "" && <span className="bt-tag warn">Stuck</span>}
                        </>
                    )}
                    trigger={
                        <>
                            <PageIcon name="code" size={14} />
                            <span className="bt-path">{shownEntry !== "" ? shownEntry : "Script"}</span>
                            <Icon name="chev" />
                        </>
                    }
                    label="Script"
                    search="Script"
                    className="bt-entry"
                    disabled={files == null}
                />
                <label className="field select-field bt-world" htmlFor={`${id}-world`}>
                    <select
                        id={`${id}-world`}
                        aria-label="World"
                        value={world}
                        onChange={(e) => setWorld(Number(e.target.value))}
                    >
                        {realm.worlds.map((w) => (
                            <option key={w} value={w}>
                                World {w}
                            </option>
                        ))}
                    </select>
                    <Icon name="chev" />
                </label>
                <button type="submit" className="btn primary" disabled={busy || shownEntry === ""}>
                    {busy ? <span className="bt-spin" aria-hidden /> : <Icon name="check" />}
                    Assign
                </button>
            </div>
            {unknownEntry && <p className="bt-why bad">No file {initialEntry}</p>}
            {why !== "" && (
                <p className="bt-why bad" role="alert">
                    {why}
                </p>
            )}
            {errors.length > 0 && (
                <ul className="bt-errors" role="alert" aria-label="Compile errors">
                    {errors.map((e, i) => (
                        <li key={i}>
                            <a className="bt-err-at num" href={labHref(e.file)}>
                                {places.get(e) ?? e.file}
                            </a>
                            <span>{e.message}</span>
                        </li>
                    ))}
                </ul>
            )}
        </form>
    );
}

/** An action under way, or its refusal. */
type Doing = {what: "start" | "stop" | "remove"} | {what: "refused"; why: string} | null;

/**
 * A bot's own buttons: Start or Stop as it is wanted, and Remove (asked twice); `compact` the list's, icons alone but
 * Remove left to the bot's page.
 */
export function RunButtons({
    bot,
    compact,
    onBot,
    onRemoved,
}: {
    bot: HostedBot;
    compact: boolean;
    onBot: (b: HostedBot) => void;
    onRemoved?: () => void;
}) {
    const [doing, setDoing] = useState<Doing>(null);
    const [asking, setAsking] = useState(false);
    useEffect(() => {
        if (!asking) return;
        const t = setTimeout(() => setAsking(false), 4000);
        return () => clearTimeout(t);
    }, [asking]);
    const run = (what: "start" | "stop" | "remove") => {
        setDoing({what});
        const done = (e: unknown) => setDoing({what: "refused", why: refusal(e)});
        if (what === "remove") {
            removeBot(bot.realm, bot.character).then(() => {
                setDoing(null);
                onRemoved?.();
            }, done);
            return;
        }
        (what === "start" ? startBot : stopBot)(bot.realm, bot.character).then((b) => {
            setDoing(null);
            onBot(b);
        }, done);
    };
    const busy = doing != null && doing.what !== "refused";
    const wanted = bot.running;
    const label = wanted ? "Stop" : "Start";
    return (
        <span className="bt-run">
            {doing?.what === "refused" && (
                <span className="bt-refused bad" role="alert">
                    {compact ? (
                        <Tooltip content={doing.why}>
                            <span className="bt-refused-i" aria-label={doing.why}>
                                <Icon name="alert" />
                            </span>
                        </Tooltip>
                    ) : (
                        doing.why
                    )}
                </span>
            )}
            <button
                type="button"
                className={"btn" + (compact ? " sm icon ghost" : wanted ? "" : " primary")}
                disabled={busy}
                aria-label={compact ? `${label} ${bot.character}` : undefined}
                onClick={() => run(wanted ? "stop" : "start")}
            >
                {busy && doing.what !== "remove" ? (
                    <span className="bt-spin" aria-hidden />
                ) : wanted ? (
                    <span className="bt-stop-i" aria-hidden />
                ) : (
                    <PageIcon name="play" size={14} />
                )}
                {!compact && label}
            </button>
            {!compact && (
                <button
                    type="button"
                    className={"btn" + (asking ? " danger" : " ghost")}
                    disabled={busy}
                    onClick={() => {
                        if (asking) run("remove");
                        else setAsking(true);
                    }}
                >
                    {busy && doing.what === "remove" ? <span className="bt-spin" aria-hidden /> : <Icon name="x" />}
                    {asking ? "Remove?" : "Remove"}
                </button>
            )}
        </span>
    );
}

/**
 * A bot behind what its owner saved (its files changed since, or an earlier bot API): Update assigns its script again,
 * as it stands, on its world; a script that no longer compiles says so, its first error a link to the lab.
 */
export function UpdateButton({bot, onBot, compact}: {bot: HostedBot; onBot: (b: HostedBot) => void; compact: boolean}) {
    const [busy, setBusy] = useState(false);
    const [why, setWhy] = useState<{text: string; file: string | null} | null>(null);
    const update = () => {
        setBusy(true);
        setWhy(null);
        assign(bot.realm, bot.character, bot.entry, bot.world).then(
            (b) => {
                setBusy(false);
                onBot(b);
            },
            (e: unknown) => {
                setBusy(false);
                const first = compileErrors(e).at(0);
                setWhy(
                    first
                        ? {text: `${first.file}: ${first.message}`, file: first.file}
                        : {text: refusal(e), file: null},
                );
            },
        );
    };
    return (
        <span className="bt-run">
            {why != null &&
                (compact ? (
                    <Tooltip content={why.text}>
                        <span className="bt-refused bad" role="alert" aria-label={why.text}>
                            <Icon name="alert" />
                        </span>
                    </Tooltip>
                ) : (
                    <span className="bt-refused bad" role="alert">
                        {why.file != null ? (
                            <a className="bt-err-at" href={labHref(why.file)}>
                                {why.text}
                            </a>
                        ) : (
                            why.text
                        )}
                    </span>
                ))}
            <button type="button" className={"btn" + (compact ? " sm" : "")} disabled={busy} onClick={update}>
                {busy ? <span className="bt-spin" aria-hidden /> : <PageIcon name="restart" size={14} />}
                Update
            </button>
        </span>
    );
}
