import {useState, type ReactNode} from "react";

/**
 * A button asked twice: clicked, it turns into Confirm in its place, at the width of the wider of the two; clicked
 * again, it acts. Leaving it, or Escape, takes the question back.
 */
export function ConfirmButton({
    label,
    icon,
    onConfirm,
    disabled = false,
    className,
    ghost = false,
}: {
    label: string;
    icon?: ReactNode;
    onConfirm: () => void;
    disabled?: boolean;
    /** The button's size and place: `sm`, the page's own. */
    className?: string;
    /** A ghost button until it is asked. */
    ghost?: boolean;
}) {
    const [asked, setAsked] = useState(false);
    const cls = "btn" + (className ? ` ${className}` : "") + (asked ? " danger" : ghost ? " ghost" : "");
    return (
        <button
            type="button"
            className={cls}
            disabled={disabled}
            onBlur={() => setAsked(false)}
            onKeyDown={(e) => {
                if (e.key === "Escape") setAsked(false);
            }}
            onClick={(e) => {
                if (asked) {
                    setAsked(false);
                    onConfirm();
                    return;
                }
                // A click focuses no button in some browsers: leaving it would not take the question back.
                e.currentTarget.focus();
                setAsked(true);
            }}
        >
            {icon}
            <span className="confirm-label">
                <span className={asked ? "off" : undefined}>{label}</span>
                <span className={asked ? undefined : "off"}>Confirm</span>
            </span>
        </button>
    );
}
