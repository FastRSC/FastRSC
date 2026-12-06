import {type ReactNode, useEffect, useMemo, useRef, useState} from "react";
import type {ItemFacts} from "@livemap/ItemGrid";
import {questStageLabel} from "@livemap/quests";
import {ApiError} from "../home/api";
import {num} from "../home/numbers";
import {type Box, type EditOutcome, fetchEdit, sendEdit, type StaffEdit} from "./api";
import {Problem} from "./Player";

/** The capabilities an edit needs, by its kind (`StaffRules`): what the page offers the viewer. */
export interface EditPowers {
    items: boolean;
    forceEquip: boolean;
    spawn: boolean;
    stats: boolean;
    location: boolean;
    fatigue: boolean;
    quests: boolean;
    cache: boolean;
}

export function editPowers(capabilities: readonly string[]): EditPowers {
    return {
        items: capabilities.includes("edit_items"),
        forceEquip: capabilities.includes("force_equip"),
        spawn: capabilities.includes("spawn_items"),
        stats: capabilities.includes("edit_stats"),
        location: capabilities.includes("edit_location"),
        fatigue: capabilities.includes("edit_fatigue"),
        quests: capabilities.includes("edit_quests"),
        cache: capabilities.includes("edit_cache"),
    };
}

export const anyPower = (p: EditPowers) => Object.values(p).some((v) => v);

/** An edit staged for confirming: what it is, and what the page saw before and expects after. */
export interface Draft {
    edit: StaffEdit;
    what: string;
    before: string;
    after: string;
}

/** The page's one edit at a time: staged, then sent, then its world's outcome. */
export interface Editor {
    draft: Draft | null;
    stage: (d: Draft) => void;
    cancel: () => void;
    confirm: () => void;
    sending: boolean;
    outcome: EditOutcome | null;
    error: unknown;
}

const newId = () => crypto.randomUUID();

/**
 * The editor of the character: an edit confirmed is sent under an id drawn once for it, sent again under the same id
 * while its answer is lost, and asked after until made or refused; `made` runs once it is.
 */
export function useEditor(realm: string, name: string, made: () => void): Editor {
    const [draft, setDraft] = useState<Draft | null>(null);
    const [sending, setSending] = useState(false);
    const [outcome, setOutcome] = useState<EditOutcome | null>(null);
    const [error, setError] = useState<unknown>(null);
    const aliveRef = useRef(true);
    const gone = () => !aliveRef.current;
    const madeRef = useRef(made);
    useEffect(() => {
        madeRef.current = made;
    });
    useEffect(() => {
        aliveRef.current = true;
        return () => {
            aliveRef.current = false;
        };
    }, []);
    const confirm = () => {
        if (!draft || sending) return;
        const id = newId();
        const edit = draft.edit;
        setSending(true);
        setError(null);
        setOutcome(null);
        void (async () => {
            let o: EditOutcome | null = null;
            for (let tries = 0; !gone(); tries++) {
                try {
                    o = o == null ? await sendEdit(realm, name, id, edit) : await fetchEdit(id);
                    if (gone()) return;
                    setOutcome(o);
                    if (o.status !== "pending") break;
                } catch (e) {
                    // A refusal answers the edit; a lost answer is asked again under the same id.
                    if (gone()) return;
                    if (e instanceof ApiError && e.status !== 0 && e.status < 500) {
                        setError(e);
                        break;
                    }
                    await new Promise((r) => setTimeout(r, Math.min(5000, 500 * 2 ** Math.min(tries, 4))));
                }
            }
            if (gone()) return;
            setSending(false);
            setDraft(null);
            if (o?.status === "applied") madeRef.current();
        })();
    };
    return {
        draft,
        stage: (d) => {
            if (sending) return;
            setDraft(d);
            setOutcome(null);
            setError(null);
        },
        cancel: () => !sending && setDraft(null),
        confirm,
        sending,
        outcome,
        error,
    };
}

/** An outcome's before and after, the values it changed. */
export function changeText(before: Record<string, unknown> | null, after: Record<string, unknown> | null): string {
    if (!before || !after) return "";
    const show = (v: unknown) =>
        typeof v === "number" ? num(v) : typeof v === "string" ? v : v == null ? "—" : JSON.stringify(v);
    const keys = [...new Set([...Object.keys(before), ...Object.keys(after)])];
    const changed = keys.filter((k) => JSON.stringify(before[k]) !== JSON.stringify(after[k]));
    return (changed.length > 0 ? changed : keys).map((k) => `${k} ${show(before[k])} → ${show(after[k])}`).join(" · ");
}

/** The bar of the staged edit, its confirm, and the last edit's outcome. */
export function EditBar({editor}: {editor: Editor}) {
    const {draft, outcome, error, sending} = editor;
    if (!draft && !outcome && error == null) return null;
    return (
        <section className="card st-editbar" aria-live="polite">
            {draft && (
                <>
                    <span className="st-edit-what">{draft.what}</span>
                    <span className="num">
                        {draft.before === "" ? draft.after : `${draft.before} → ${draft.after}`}
                    </span>
                    <span className="spacer" />
                    {sending ? (
                        <span className="muted">{outcome?.world != null ? `World ${outcome.world}…` : "Sending…"}</span>
                    ) : (
                        <>
                            <button type="button" className="btn sm" onClick={editor.cancel}>
                                Cancel
                            </button>
                            <button type="button" className="btn sm primary" onClick={editor.confirm}>
                                Confirm
                            </button>
                        </>
                    )}
                </>
            )}
            {!draft && outcome && (
                <>
                    <span className={outcome.status === "applied" ? "good" : "st-gave"}>{outcome.status}</span>
                    <span>{outcome.line}</span>
                    <span className="num muted">{changeText(outcome.before, outcome.after)}</span>
                </>
            )}
            {!draft && <Problem error={error} />}
        </section>
    );
}

/** A number typed into a field: null for none or not whole. */
export const whole = (s: string): number | null => (/^-?\d+$/.test(s.trim()) ? Number(s.trim()) : null);

function NumberField({
    label,
    value,
    onChange,
    width = 72,
}: {
    label: string;
    value: string;
    onChange: (v: string) => void;
    width?: number;
}) {
    return (
        <label className="field st-num-field" style={{width}}>
            <input
                aria-label={label}
                placeholder={label}
                inputMode="numeric"
                value={value}
                onChange={(e) => onChange(e.target.value)}
            />
        </label>
    );
}

/** An item slot the page shows: its place in its container (an equipment slot's number), what and how many. */
export interface EditCell {
    slot: number;
    item: number;
    amount: number;
    noted: boolean;
    worn?: boolean;
}

export const BOX_NAME: Record<Box, string> = {inventory: "Inventory", bank: "Bank", equipment: "Equipment"};

/** A new stack: an item found by name or id, how many, noted or not, into the inventory or the bank. */
export function Spawn({
    to,
    facts,
    editor,
    onStaged,
}: {
    to: "inventory" | "bank";
    facts: ItemFacts | undefined;
    editor: Editor;
    onStaged?: () => void;
}) {
    const [find, setFind] = useState("");
    const [item, setItem] = useState<number | null>(null);
    const [amount, setAmount] = useState("1");
    const [noted, setNoted] = useState(false);
    const matches = useMemo(() => {
        const q = find.trim().toLowerCase();
        if (q === "" || item != null) return [];
        // An id typed is offered first, named or not: the world refuses one it has no item for.
        const out: {id: number; name: string}[] = /^\d+$/.test(q)
            ? [{id: Number(q), name: facts?.[q]?.name ?? `Item ${q}`}]
            : [];
        for (const [id, d] of Object.entries(facts ?? {})) {
            if (out.length >= 8) break;
            const label = d.name ?? "";
            if (id !== q && label !== "" && label.toLowerCase().includes(q)) out.push({id: Number(id), name: label});
        }
        return out;
    }, [facts, find, item]);
    const n = whole(amount);
    const def = item == null ? undefined : facts?.[String(item)];
    const noteable = to === "inventory" && def != null && def.stackable !== true;
    return (
        <div className="st-edit-row st-spawn">
            <div className="st-spawn-find">
                <label className="field st-reason">
                    <input
                        aria-label="Item"
                        placeholder="Item"
                        value={find}
                        onChange={(e) => {
                            setFind(e.target.value);
                            setItem(null);
                        }}
                    />
                </label>
                {matches.length > 0 && (
                    <div className="st-matches" role="listbox">
                        {matches.map((m) => (
                            <button
                                key={m.id}
                                type="button"
                                role="option"
                                aria-selected={false}
                                className="st-match"
                                onClick={() => {
                                    setItem(m.id);
                                    setFind(m.name);
                                }}
                            >
                                <span>{m.name}</span>
                                <span className="num muted">{m.id}</span>
                            </button>
                        ))}
                    </div>
                )}
            </div>
            <NumberField label="Amount" value={amount} onChange={setAmount} width={110} />
            {noteable && (
                <label className="st-check">
                    <input type="checkbox" checked={noted} onChange={(e) => setNoted(e.target.checked)} />
                    Noted
                </label>
            )}
            <button
                type="button"
                className="btn sm primary"
                disabled={item == null || n == null || n < 1}
                onClick={() => {
                    if (item == null || n == null) return;
                    editor.stage({
                        edit: {kind: "spawn", to, item, noted: noted && noteable, amount: n},
                        what: `${def?.name ?? `Item ${item}`}${noted && noteable ? " (noted)" : ""} · ${BOX_NAME[to]}`,
                        before: "",
                        after: `+${num(n)}`,
                    });
                    onStaged?.();
                }}
            >
                Spawn
            </button>
        </div>
    );
}

/** A quest's stage to set: -1 complete, 0 not started. */
export function QuestStage({quest, name, stage, editor}: {quest: number; name: string; stage: number; editor: Editor}) {
    const [v, setV] = useState(String(stage));
    const n = whole(v);
    return (
        <div className="st-edit-row">
            <NumberField label="Stage" value={v} onChange={setV} width={64} />
            <button type="button" className="btn sm" onClick={() => setV("-1")}>
                Complete
            </button>
            <button type="button" className="btn sm" onClick={() => setV("0")}>
                Reset
            </button>
            <button
                type="button"
                className="btn sm primary"
                disabled={n == null || n < -1 || n === stage}
                onClick={() =>
                    n != null &&
                    editor.stage({
                        edit: {kind: "quest", quest, stage: n},
                        what: name,
                        before: questStageLabel(stage),
                        after: questStageLabel(n),
                    })
                }
            >
                Set
            </button>
        </div>
    );
}

type CacheType = "int" | "string" | "boolean" | "long";
const CACHE_TYPES: CacheType[] = ["int", "long", "boolean", "string"];

/** A cache key's value to set, or the key to delete; with no key given, a new one. */
export function CacheEdit({
    entry,
    editor,
    children,
}: {
    entry: {key: string; type: CacheType; value: string} | null;
    editor: Editor;
    children?: ReactNode;
}) {
    const [key, setKey] = useState(entry?.key ?? "");
    const [type, setType] = useState<CacheType>(entry?.type ?? "int");
    const [value, setValue] = useState(entry?.value ?? "");
    const k = entry?.key ?? key.trim();
    return (
        <div className="st-edit-row">
            {children}
            {!entry && (
                <>
                    <label className="field st-reason">
                        <input
                            aria-label="Key"
                            placeholder="Key"
                            value={key}
                            onChange={(e) => setKey(e.target.value)}
                        />
                    </label>
                    <label className="field st-rank-field">
                        <select aria-label="Type" value={type} onChange={(e) => setType(e.target.value as CacheType)}>
                            {CACHE_TYPES.map((t) => (
                                <option key={t} value={t}>
                                    {t}
                                </option>
                            ))}
                        </select>
                    </label>
                </>
            )}
            <label className="field st-reason">
                <input
                    aria-label="Value"
                    placeholder="Value"
                    value={value}
                    onChange={(e) => setValue(e.target.value)}
                />
            </label>
            <button
                type="button"
                className="btn sm primary"
                disabled={k === "" || value.trim() === ""}
                onClick={() =>
                    editor.stage({
                        edit: {kind: "cache", key: k, type, value: value.trim()},
                        what: `Cache ${k}`,
                        before: entry?.value ?? "—",
                        after: value.trim(),
                    })
                }
            >
                {entry ? "Set" : "Add"}
            </button>
            {entry && (
                <button
                    type="button"
                    className="btn sm danger"
                    onClick={() =>
                        editor.stage({
                            edit: {kind: "cache", key: entry.key, type: null, value: null},
                            what: `Cache ${entry.key}`,
                            before: entry.value,
                            after: "—",
                        })
                    }
                >
                    Delete
                </button>
            )}
        </div>
    );
}
