import type {ReactNode} from "react";
import {Combobox} from "@base-ui/react/combobox";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import "../ui/popup.css";
import "./picker.css";
import {Empty} from "../ui/Empty";

/** A heading's items in a picker's list. */
export interface PickGroup<T> {
    label: string;
    items: T[];
}

/**
 * A choice from grouped items in a list over the page, a search at its top filtering them as it is typed: the arrows
 * move through them, Enter picks, Escape closes. `trigger` is the button's face; `row` an item's line in the list,
 * `text` what the search matches and what the list reads out.
 */
export function Picker<T>({
    groups,
    value,
    onPick,
    keyOf,
    text,
    row,
    trigger,
    label,
    search,
    className,
    disabled = false,
    onOpen,
}: {
    groups: readonly PickGroup<T>[];
    value: T | null;
    onPick: (item: T) => void;
    keyOf: (item: T) => string;
    text: (item: T) => string;
    row: (item: T) => ReactNode;
    trigger: ReactNode;
    label: string;
    search: string;
    className?: string;
    disabled?: boolean;
    /** The list opening, or closing. */
    onOpen?: (open: boolean) => void;
}) {
    const shown = groups.filter((g) => g.items.length > 0);
    return (
        <Combobox.Root
            items={shown}
            value={value}
            onValueChange={(v) => {
                if (v != null) onPick(v);
            }}
            itemToStringLabel={(v) => text(v)}
            isItemEqualToValue={(a, b) => keyOf(a) === keyOf(b)}
            autoHighlight
            disabled={disabled}
            onOpenChange={onOpen}
        >
            <Combobox.Trigger className={"btn pk-trigger" + (className ? ` ${className}` : "")} aria-label={label}>
                {trigger}
            </Combobox.Trigger>
            <Combobox.Portal className="ov">
                <Combobox.Positioner className="pop-at" align="start" sideOffset={4}>
                    <Combobox.Popup className="panel surface pop pk-pop" aria-label={label}>
                        <label className="field pk-find">
                            <Icon name="search" />
                            <Combobox.Input placeholder={search} aria-label={search} spellCheck={false} />
                        </label>
                        <Combobox.Empty>
                            <Empty />
                        </Combobox.Empty>
                        <Combobox.List className="pk-list">
                            {(g: PickGroup<T>) => (
                                <Combobox.Group key={g.label} items={g.items} className="pk-group">
                                    <Combobox.GroupLabel className="pk-sep">{g.label}</Combobox.GroupLabel>
                                    <Combobox.Collection>
                                        {(item: T) => (
                                            <Combobox.Item key={keyOf(item)} value={item} className="list-row pk-row">
                                                {row(item)}
                                            </Combobox.Item>
                                        )}
                                    </Combobox.Collection>
                                </Combobox.Group>
                            )}
                        </Combobox.List>
                    </Combobox.Popup>
                </Combobox.Positioner>
            </Combobox.Portal>
        </Combobox.Root>
    );
}
