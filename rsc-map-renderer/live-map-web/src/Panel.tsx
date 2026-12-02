import type {ReactNode} from "react";
import {Icon} from "@world3d";

/** One switch: its label, whether it is on, and the swatch of its mark on the map. */
export interface SwitchRow<K extends string> {
    key: K;
    label: string;
    swatch?: string;
}

/** A panel in a side slot or the sheet: a title, a close button, its body and an optional footer. */
export function Panel({
    title,
    label,
    onClose,
    children,
    foot,
    control,
    headActions,
    waiting = false,
}: {
    title?: string;
    /** A small caps label in place of a title, such as an inspector's kind. */
    label?: string;
    onClose: () => void;
    children: ReactNode;
    foot?: ReactNode;
    /** The panel's name in the layout checks. */
    control: string;
    /** Buttons of the panel's own, in its head before the close button. */
    headActions?: ReactNode;
    /** Laid out but not shown, while what it shows is to come. */
    waiting?: boolean;
}) {
    return (
        <section
            className={"panel surface" + (waiting ? " panel-waiting" : "")}
            role="dialog"
            aria-label={title ?? label}
            aria-busy={waiting || undefined}
            data-control={control}
        >
            <div className="panel-head">
                {title ? <h2>{title}</h2> : <span className="section-label panel-label">{label}</span>}
                {headActions}
                <button type="button" className="btn ghost icon" aria-label="close" onClick={onClose}>
                    <Icon name="x" />
                </button>
            </div>
            <div className="panel-body">{children}</div>
            {foot != null && <div className="panel-foot">{foot}</div>}
        </section>
    );
}

/** Switch rows, under a section label when one is given; the whole row is the switch. */
export function Switches<K extends string>({
    label,
    rows,
    on,
    onChange,
    note,
}: {
    label?: string;
    rows: readonly SwitchRow<K>[];
    on: (key: K) => boolean;
    onChange: (key: K, on: boolean) => void;
    note?: string;
}) {
    return (
        <>
            {label && (
                <div className="section-label">
                    {label}
                    {note && <span className="section-note"> · {note}</span>}
                </div>
            )}
            {rows.map((r) => (
                <button
                    type="button"
                    key={r.key}
                    role="switch"
                    aria-checked={on(r.key)}
                    className="switch-row"
                    onClick={() => onChange(r.key, !on(r.key))}
                >
                    {r.swatch && <span className="swatch" style={{background: r.swatch}} />}
                    <span className="grow">{r.label}</span>
                    <span className={"switch" + (on(r.key) ? " on" : "")} aria-hidden="true" />
                </button>
            ))}
        </>
    );
}
