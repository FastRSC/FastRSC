// The notes' components (notes.ts): a status's lines, a list's column of its first, and the log, put together from
// their templates and values.
import {memo, useLayoutEffect, useRef, type ReactNode} from "react";
import {num} from "../numbers";
import {
    STATUS_LINES,
    lineParts,
    parsedTemplate,
    valueText,
    type DefNames,
    type Md,
    type NoteEntry,
    type NoteLine,
    type NoteStatus,
    type Templates,
} from "./notes.ts";
import "./notes.css";

function render(nodes: readonly Md[], values: readonly string[], key: string): ReactNode[] {
    return nodes.map((n, i) => {
        const k = `${key}.${i}`;
        switch (n.k) {
            case "text":
                return n.s;
            case "hole":
                return values[n.i] ?? "";
            case "br":
                return <br key={k} />;
            case "b":
                return <strong key={k}>{render(n.c, values, k)}</strong>;
            case "i":
                return <em key={k}>{render(n.c, values, k)}</em>;
            case "s":
                return <s key={k}>{render(n.c, values, k)}</s>;
            case "code":
                return <code key={k}>{render(n.c, values, k)}</code>;
            case "ul":
                return (
                    <ul key={k} className="nt-ul">
                        {n.items.map((item, j) => (
                            <li key={j}>{render(item, values, `${k}.${j}`)}</li>
                        ))}
                    </ul>
                );
        }
    });
}

/**
 * A line put together: its template's text, as markdown where `md`, its values in their places as text. A text given
 * whole is its own markdown source where `md`.
 */
export const NoteText = memo(function NoteText({
    line,
    md,
    templates,
    names,
}: {
    line: NoteLine;
    md: boolean;
    templates: Templates | null;
    names: DefNames | null;
}) {
    if ("text" in line) {
        const text = valueText(line.text, names);
        return <>{render(parsedTemplate([text], md), [], "w")}</>;
    }
    const {parts, v} = lineParts(line, templates);
    const values = v.map((x) => valueText(x, names));
    return <>{render(parsedTemplate(parts, md), values, "t")}</>;
});

/** A status's lines, one a row, a bullet each where it has more than one. */
export function StatusLines({
    status,
    templates,
    names = null,
}: {
    status: NoteStatus | null;
    templates: Templates | null;
    names?: DefNames | null;
}) {
    if (!status || status.lines.length === 0) return <div className="nt-none muted">—</div>;
    const lines = status.lines.slice(0, STATUS_LINES);
    if (lines.length === 1)
        return (
            <div className="nt-status">
                <NoteText line={lines[0]} md={status.md} templates={templates} names={names} />
            </div>
        );
    return (
        <ul className="nt-status nt-lines">
            {lines.map((l, i) => (
                <li key={i}>
                    <NoteText line={l} md={status.md} templates={templates} names={names} />
                </li>
            ))}
        </ul>
    );
}

/** A status's first line, as a list's column shows it. */
export function StatusFirst({
    status,
    templates,
    names = null,
}: {
    status: NoteStatus | null;
    templates: Templates | null;
    names?: DefNames | null;
}) {
    const line = status?.lines[0];
    if (!status || !line) return <span className="muted">—</span>;
    return (
        <span className="nt-first">
            <NoteText line={line} md={status.md} templates={templates} names={names} />
        </span>
    );
}

/** The log, the newest first, kept at its newest unless scrolled down. */
export function LogList({
    entries,
    templates,
    names = null,
}: {
    entries: readonly NoteEntry[];
    templates: Templates | null;
    names?: DefNames | null;
}) {
    const ref = useRef<HTMLOListElement>(null);
    const stuckRef = useRef(true);
    useLayoutEffect(() => {
        const el = ref.current;
        if (el && stuckRef.current) el.scrollTop = 0;
    }, [entries]);
    if (entries.length === 0) return <div className="nt-none muted">—</div>;
    return (
        <ol
            className="nt-log"
            ref={ref}
            onScroll={(e) => {
                stuckRef.current = e.currentTarget.scrollTop < 8;
            }}
        >
            {entries
                .slice()
                .reverse()
                .map((e, i) => (
                    <li key={entries.length - i} className="nt-entry">
                        <span className="nt-tick num">{num(e.tick)}</span>
                        <span className="nt-entry-text">
                            <NoteText line={e.line} md={e.md} templates={templates} names={names} />
                        </span>
                    </li>
                ))}
        </ol>
    );
}
