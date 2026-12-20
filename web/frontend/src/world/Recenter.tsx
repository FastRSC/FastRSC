import {Icon} from "@rsc-map-renderer/world3d";

/** The map's Recenter: the camera back on what it follows. `compact`, the icon alone. */
export function Recenter({onClick, compact = false}: {onClick: () => void; compact?: boolean}) {
    return (
        <button
            type="button"
            className={`btn surface${compact ? " icon" : ""}`}
            aria-label={compact ? "Recenter" : undefined}
            onClick={onClick}
        >
            <Icon name="follow" />
            {!compact && "Recenter"}
        </button>
    );
}
