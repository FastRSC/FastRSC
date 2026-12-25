import type {ChangeEvent} from "react";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";

/**
 * A search field: the icon, then what is typed, cleared by its ×. With `onSubmit` it is a search form, applied on
 * Enter; without, it filters as it is typed.
 */
export function SearchField({
    value,
    onChange,
    label,
    placeholder = label,
    maxLength,
    name,
    className,
    onSubmit,
}: {
    value: string;
    onChange: (e: ChangeEvent<HTMLInputElement>) => void;
    label: string;
    placeholder?: string;
    maxLength?: number;
    name?: string;
    className?: string;
    onSubmit?: () => void;
}) {
    const cls = "field find" + (className ? ` ${className}` : "");
    const input = (
        <>
            <Icon name="search" />
            <ClearableInput
                name={name}
                value={value}
                aria-label={label}
                placeholder={placeholder}
                maxLength={maxLength}
                spellCheck={false}
                autoComplete="off"
                onChange={onChange}
            />
        </>
    );
    if (onSubmit == null) return <label className={cls}>{input}</label>;
    return (
        <form
            className={cls}
            role="search"
            onSubmit={(e) => {
                e.preventDefault();
                onSubmit();
            }}
        >
            {input}
        </form>
    );
}
