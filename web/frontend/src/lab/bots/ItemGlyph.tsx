// Stand-in item pictures, drawn rather than the bake's sprites, so the page needs no website behind it.

// Keyed by lower case: the game's item names are not consistently cased ("bronze Axe", "Bronze Pickaxe").
const WOOD: Record<string, string> = {"willow logs": "#9c7a45", "oak logs": "#7a5530", logs: "#b08a55"};
const ORE: Record<string, string> = {"iron ore": "#8a4b3a", "copper ore": "#c87a3c"};
const FISH: Record<string, string> = {shark: "#8a97a8", trout: "#c58a6a", shrimps: "#e08a6c", lobster: "#c0392b"};
const METAL: Record<string, string> = {
    bronze: "#b07a45",
    iron: "#8d8f94",
    steel: "#c4c8cf",
    mithril: "#5865a8",
    adamantite: "#4f8a5b",
    rune: "#4fb3c9",
};

export function ItemGlyph({item, size}: {item: string; size: number}) {
    return (
        <svg width={size} height={size} viewBox="0 0 20 20" role="img" aria-label={item}>
            {shape(item)}
        </svg>
    );
}

function shape(name: string) {
    const item = name.toLowerCase();
    const wood = WOOD[item];
    if (wood) {
        return (
            <g>
                <rect x="2" y="6" width="15" height="8" rx="4" fill={wood} stroke="#3b2a14" />
                <ellipse cx="15" cy="10" rx="2.5" ry="4" fill="#d9b77e" stroke="#3b2a14" />
            </g>
        );
    }
    const ore = ORE[item];
    if (ore) {
        return (
            <g>
                <path d="M3 13 L6 5 L13 3 L17 9 L14 16 L6 17 Z" fill="#6d6d74" stroke="#2c2c30" />
                <circle cx="8" cy="9" r="2" fill={ore} />
                <circle cx="12" cy="12" r="1.6" fill={ore} />
            </g>
        );
    }
    const fish = FISH[item];
    if (fish) {
        return (
            <g>
                <ellipse cx="9" cy="10" rx="6.5" ry="3.5" fill={fish} stroke="#3a2016" />
                <path d="M15 10 L19 6.5 L19 13.5 Z" fill={fish} stroke="#3a2016" />
                <circle cx="5.5" cy="9.2" r="0.9" fill="#111" />
            </g>
        );
    }
    if (item === "bones") {
        return (
            <g fill="#e8e2cf" stroke="#6b6450">
                <path d="M5 13 L13 6" strokeWidth="2.6" strokeLinecap="round" />
                <circle cx="4.5" cy="12" r="1.8" />
                <circle cx="6" cy="14.5" r="1.8" />
                <circle cx="12" cy="5.5" r="1.8" />
                <circle cx="14.5" cy="7" r="1.8" />
            </g>
        );
    }
    if (item === "coins") {
        return (
            <g stroke="#6b4e0a">
                <ellipse cx="8" cy="13" rx="5" ry="2.6" fill="#e9c64a" />
                <ellipse cx="12" cy="10" rx="5" ry="2.6" fill="#f1d36a" />
                <ellipse cx="9" cy="7" rx="5" ry="2.6" fill="#f6df85" />
            </g>
        );
    }
    const metal = METAL[item.split(" ")[0]] ?? "#b07a45";
    const pick = item.includes("pickaxe");
    return (
        <g>
            <path d="M5 17 L14 6" stroke="#6b4a2b" strokeWidth="2.2" strokeLinecap="round" />
            {pick ? (
                <path d="M8 3 Q14 2 18 8" stroke={metal} strokeWidth="2.4" fill="none" strokeLinecap="round" />
            ) : (
                <path d="M12 3 L18 7 L15 10 L11 7 Z" fill={metal} stroke="#2a2016" />
            )}
        </g>
    );
}
