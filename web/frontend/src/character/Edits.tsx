import {type ReactNode, useMemo, useState} from "react";
import type {ItemFacts} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {num} from "../home/numbers";
import type {Box, EditOutcome, StaffEdit} from "../staff/api";
import {refusalText} from "./draft";

/** The capabilities an edit needs, by its kind (`StaffRules`): what the panels offer the viewer. */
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

export const anyPower = (p: EditPowers) => Object.values(p).some((v) => v);

/** An edit drafted: what it is, and what the panels showed before it and show after. */
export interface Draft {
    edit: StaffEdit;
    what: string;
    before: string;
    after: string;
}

/** What came of a save: made, refused with its line, or still on its way to the world. */
export type Outcome = Pick<EditOutcome, "status" | "line" | "world">;

/**
 * The panels' edits: each staged one shown in place on what the ones before it left, then saved together, all of them
 * made or none; an editor that makes each edit as it is staged keeps no drafts.
 */
export interface Editor {
    drafts: readonly Draft[];
    stage: (d: Draft) => void;
    remove: (i: number) => void;
    discard: () => void;
    save: () => void;
    sending: boolean;
    outcome: Outcome | null;
    /** The draft a refused save named, from 0; null for none. */
    refused: number | null;
    error: unknown;
}

/**
 * The drafts, each removable, with their save and discard; the last save's outcome, `problem` for its error. Kept to the
 * foot of what it is in (position: sticky), over what is under it, so that what is staged moves nothing.
 */
export function EditBar({editor, problem}: {editor: Editor; problem?: ReactNode}) {
    const {drafts, outcome, error, sending, refused} = editor;
    if (drafts.length === 0 && !outcome && error == null) return null;
    return (
        <section className="card st-editbar" aria-live="polite">
            {drafts.length > 0 && (
                <ol className="st-drafts" aria-label="Changes">
                    {drafts.map((d, i) => (
                        <li key={i} className={i === refused ? "st-refused" : undefined}>
                            <span className="st-edit-what">{d.what}</span>
                            <span className="num">{d.before === "" ? d.after : `${d.before} → ${d.after}`}</span>
                            <button
                                type="button"
                                className="st-draft-x"
                                aria-label={`Remove ${d.what}`}
                                disabled={sending}
                                onClick={() => editor.remove(i)}
                            >
                                ×
                            </button>
                        </li>
                    ))}
                </ol>
            )}
            <div className="st-editbar-row">
                {outcome?.status === "refused" && <span className="st-gave">{refusalText(outcome.line)}</span>}
                {outcome?.status === "applied" && drafts.length === 0 && (
                    <>
                        <span className="good">applied</span>
                        <span>{(outcome.line ?? "").split("\n").join(" · ")}</span>
                    </>
                )}
                {problem}
                <span className="spacer" />
                {drafts.length > 0 &&
                    (sending ? (
                        <span className="muted">{outcome?.world != null ? `World ${outcome.world}…` : "Saving…"}</span>
                    ) : (
                        <>
                            <button type="button" className="btn sm" onClick={editor.discard}>
                                Discard
                            </button>
                            <button type="button" className="btn sm primary" onClick={editor.save}>
                                Save
                            </button>
                        </>
                    ))}
            </div>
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

/** An item slot the panels show: its place in its container (an equipment slot's number), what and how many. */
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
