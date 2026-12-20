import {useEffect, useMemo, useRef, useState} from "react";
import {defCount, has, npc} from "./gamedata/index.ts";
import type {Realm} from "./lang/api.ts";

/** The most matches listed at once; typing narrows past them. */
const SHOWN = 60;

/** An NPC as the picker lists it: its name, and its level where it fights, as the game's menu names it. */
interface Row {
    id: number;
    label: string;
    key: string;
}

function rowsOf(realm: Realm): Row[] {
    const rows: Row[] = [];
    for (let id = 0; id < defCount("npc"); id++) {
        if (!has(realm, "npc", id)) continue;
        const d = npc(id, realm);
        if (d.name.trim() === "") continue;
        const label = d.attackable ? `${d.name} (level-${String(d.combatLevel)})` : d.name;
        rows.push({id, label, key: label.toLowerCase()});
    }
    return rows.sort((a, b) => a.key.localeCompare(b.key) || a.id - b.id);
}

/**
 * The NPCs of `realm` by name, narrowed as `Spawn NPC` is typed into: a click or Enter on one spawns it (`onPick`), and
 * Escape or a press outside closes it.
 */
export function NpcPicker({realm, onPick, onClose}: {realm: Realm; onPick: (id: number) => void; onClose: () => void}) {
    const rows = useMemo(() => rowsOf(realm), [realm]);
    const [query, setQuery] = useState("");
    const [at, setAt] = useState(0);
    const rootRef = useRef<HTMLDivElement>(null);
    const words = query
        .toLowerCase()
        .split(/\s+/)
        .filter((w) => w !== "");
    const matches = rows.filter((r) => words.every((w) => r.key.includes(w))).slice(0, SHOWN);
    const on = Math.min(at, matches.length - 1);

    useEffect(() => {
        const press = (e: PointerEvent) => {
            if (!(e.target instanceof Node && rootRef.current?.contains(e.target))) onClose();
        };
        document.addEventListener("pointerdown", press, true);
        return () => document.removeEventListener("pointerdown", press, true);
    }, [onClose]);
    useEffect(() => {
        rootRef.current?.querySelector(".bl-picker-row.on")?.scrollIntoView({block: "nearest"});
    }, [on, query]);

    return (
        <div className="bl-picker" ref={rootRef}>
            <div className="bl-picker-head">Spawn NPC</div>
            <input
                className="bl-picker-input"
                aria-label="Spawn NPC"
                autoFocus
                spellCheck={false}
                value={query}
                onChange={(e) => {
                    setQuery(e.target.value);
                    setAt(0);
                }}
                onKeyDown={(e) => {
                    if (e.key === "Escape") onClose();
                    else if (e.key === "ArrowDown") setAt(Math.min(on + 1, matches.length - 1));
                    else if (e.key === "ArrowUp") setAt(Math.max(on - 1, 0));
                    else if (e.key === "Enter" && on >= 0) onPick(matches[on].id);
                    else return;
                    e.preventDefault();
                }}
            />
            <div className="bl-picker-list" role="listbox" aria-label="NPCs">
                {matches.map((r, i) => (
                    <div
                        key={r.id}
                        role="option"
                        aria-selected={i === on}
                        className={`bl-picker-row${i === on ? " on" : ""}`}
                        onPointerEnter={() => setAt(i)}
                        onClick={() => onPick(r.id)}
                    >
                        {r.label}
                    </div>
                ))}
                {matches.length === 0 && <div className="bl-picker-none">No NPC</div>}
            </div>
        </div>
    );
}
