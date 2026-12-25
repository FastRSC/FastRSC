import type {ReactNode} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";

/**
 * A choice from a short list, the browser's own: a field's box, the value, the arrow on its right. `children` are the
 * `<option>`s (and `<optgroup>`s); `sm` the height of a small button, for a row of them.
 */
export function Select({
    label,
    value,
    onChange,
    children,
    className,
    sm = false,
    disabled = false,
    id,
}: {
    /** What it chooses, for the reader of the page. */
    label: string;
    value: string | number;
    onChange: (value: string) => void;
    children: ReactNode;
    className?: string;
    sm?: boolean;
    disabled?: boolean;
    id?: string;
}) {
    return (
        <label className={"field select-field" + (sm ? " sm" : "") + (className ? ` ${className}` : "")}>
            <select
                id={id}
                aria-label={label}
                value={value}
                disabled={disabled}
                onChange={(e) => onChange(e.target.value)}
            >
                {children}
            </select>
            <Icon name="chev" />
        </label>
    );
}
