import {useEffect, useRef, useState} from "react";
import type {Draft, EditPowers, Editor} from "../character/Edits";
import {refusedDraft} from "../character/draft";
import {ApiError} from "../home/api";
import {type EditOutcome, fetchEdit, sendEdit, type StaffEdit} from "./api";

/** The capabilities an edit needs, by its kind (`StaffRules`), from the viewer's. */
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

const newId = () => crypto.randomUUID();

/**
 * The editor of the character: a save sends the drafts as one batch under an id drawn once for it, sent again under the
 * same id while its answer is lost, and asked after until made or refused; `made` is given the edits once they are
 * made, the drafts kept where they are refused.
 */
export function useEditor(realm: string, name: string, made: (edits: readonly StaffEdit[]) => void): Editor {
    const [drafts, setDrafts] = useState<readonly Draft[]>([]);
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
    const fresh = () => {
        setOutcome(null);
        setError(null);
    };
    const save = () => {
        if (drafts.length === 0 || sending) return;
        const id = newId();
        const edit = {kind: "batch", edits: drafts.map((d) => d.edit)} satisfies StaffEdit;
        setSending(true);
        fresh();
        void (async () => {
            let o: EditOutcome | null = null;
            for (let tries = 0; !gone(); tries++) {
                try {
                    o = o == null ? await sendEdit(realm, name, id, edit) : await fetchEdit(id);
                    if (gone()) return;
                    setOutcome(o);
                    if (o.status !== "pending") break;
                } catch (e) {
                    // A refusal answers the save; a lost answer is asked again under the same id.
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
            if (o?.status === "applied") {
                setDrafts([]);
                madeRef.current(edit.edits);
            }
        })();
    };
    return {
        drafts,
        stage: (d) => {
            if (sending) return;
            setDrafts((l) => [...l, d]);
            fresh();
        },
        remove: (i) => {
            if (sending) return;
            setDrafts((l) => l.filter((_, k) => k !== i));
            fresh();
        },
        discard: () => {
            if (sending) return;
            setDrafts([]);
            fresh();
        },
        save,
        sending,
        outcome,
        refused: outcome?.status === "refused" ? refusedDraft(outcome.line) : null,
        error,
    };
}
