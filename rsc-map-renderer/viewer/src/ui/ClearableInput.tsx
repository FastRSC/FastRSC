import {useCallback, useRef, useState, type InputHTMLAttributes, type KeyboardEvent, type Ref} from "react";
import {Icon} from "./icons";
import "./clearable.css";

type Props = InputHTMLAttributes<HTMLInputElement> & {
    ref?: Ref<HTMLInputElement>;
    /** Called in place of emptying the field through its own change handler. */
    onClear?: () => void;
    /** Whether Escape clears it: false where Escape already means something there, such as closing its panel. */
    escapeClears?: boolean;
};

/**
 * A text field with a clear button at its end while it holds text. Clearing goes through the field's own change
 * handler, as typing would, and leaves the focus in it. The field keeps its own class and look; the box around it takes
 * its place in the row, growing as a `flex: 1` field would.
 */
export function ClearableInput({ref, onClear, escapeClears = true, style, onChange, onKeyDown, ...rest}: Props) {
    const inputRef = useRef<HTMLInputElement | null>(null);
    const setRef = useCallback(
        (el: HTMLInputElement | null) => {
            inputRef.current = el;
            if (typeof ref === "function") ref(el);
            else if (ref) ref.current = el;
        },
        [ref],
    );
    const controlled = rest.value !== undefined;
    const [typed, setTyped] = useState(() => String(rest.defaultValue ?? ""));
    const text = controlled ? String(rest.value) : typed;
    const clearable = text !== "" && !rest.disabled && !rest.readOnly;

    const clear = () => {
        const input = inputRef.current;
        if (!input) return;
        if (onClear) {
            onClear();
        } else {
            // React hears a value set past its own tracker as typed.
            Reflect.set(HTMLInputElement.prototype, "value", "", input);
            input.dispatchEvent(new Event("input", {bubbles: true}));
        }
        input.focus();
    };
    const keyDown = (e: KeyboardEvent<HTMLInputElement>) => {
        onKeyDown?.(e);
        if (!escapeClears || e.key !== "Escape" || e.defaultPrevented || e.nativeEvent.isComposing || !clearable)
            return;
        e.preventDefault();
        clear();
    };

    return (
        <span className="clearable">
            <input
                {...rest}
                ref={setRef}
                style={{...style, paddingInlineEnd: "var(--clear-reserve, var(--clear-w))"}}
                onChange={(e) => {
                    if (!controlled) setTyped(e.target.value);
                    onChange?.(e);
                }}
                onKeyDown={keyDown}
            />
            {clearable && (
                <button
                    type="button"
                    className="clearable-x"
                    aria-label="Clear"
                    // Out of the tab order: Escape clears from the field, which keeps the focus.
                    tabIndex={-1}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={clear}
                >
                    <Icon name="x" size={12} />
                </button>
            )}
        </span>
    );
}
