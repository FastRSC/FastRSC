import {asset, onAssetsChange, versioned} from "./api";

export interface ItemAtlasIndex {
    baked: number;
    width: number;
    height: number;
    frames: Map<number, {x: number; y: number; w: number; h: number}>;
}

interface BakedItemAtlas {
    baked: number;
    width: number;
    height: number;
    frames: {id: number; x: number; y: number; w: number; h: number}[];
}

let itemAtlasPromise: Promise<ItemAtlasIndex | null> | null = null;
onAssetsChange(() => {
    itemAtlasPromise = null;
});

/** The baked item sprite atlas, fetched once per bake; null when it cannot be loaded. */
export function getItemAtlas(): Promise<ItemAtlasIndex | null> {
    itemAtlasPromise ??= versioned("/api/world3d/item-atlas.json")
        .then((url) => fetch(url))
        .then((r) => (r.ok ? (r.json() as Promise<BakedItemAtlas>) : null))
        .then((idx) => {
            if (!idx) return null;
            const frames = new Map<number, {x: number; y: number; w: number; h: number}>();
            for (const f of idx.frames) frames.set(f.id, f);
            return {baked: idx.baked, width: idx.width, height: idx.height, frames};
        })
        .catch(() => null);
    return itemAtlasPromise;
}

/**
 * Fetches the item atlas and its image ahead of the first slot that draws one, so a card opening shows its sprites
 * with its stacks rather than ids first.
 */
export function preloadItemAtlas(): void {
    void getItemAtlas().then((atlas) => {
        if (!atlas) return;
        const img = new Image();
        img.src = itemAtlasUrl(atlas);
        img.decode().catch(() => undefined);
    });
}

function itemAtlasUrl(atlas: ItemAtlasIndex): string {
    return `${asset("/api/world3d/item-atlas.png")}?v=${atlas.baked}`;
}

/**
 * The scale that draws an atlas frame at the size the game's inventory does: the atlas is baked at the ground item's
 * size, twice the inventory's.
 */
export const ITEM_GAME_SCALE = 0.5;

/**
 * An item's sprite scaled to fit a `box`-pixel square, at most `maxScale` times the atlas's size; its id as text while
 * there is no sprite.
 */
export function ItemIcon({
    atlas,
    id,
    box,
    maxScale = 2,
}: {
    atlas: ItemAtlasIndex | null;
    id: number;
    box: number;
    maxScale?: number;
}) {
    const f = atlas?.frames.get(id);
    if (!atlas || !f) {
        return <span style={{fontSize: 10, opacity: 0.5}}>#{id}</span>;
    }
    const s = Math.min((box - 2) / f.w, (box - 2) / f.h, maxScale);
    return (
        <div
            style={{
                width: f.w * s,
                height: f.h * s,
                backgroundImage: `url(${itemAtlasUrl(atlas)})`,
                backgroundSize: `${atlas.width * s}px ${atlas.height * s}px`,
                backgroundPosition: `${-f.x * s}px ${-f.y * s}px`,
                imageRendering: "pixelated",
            }}
        />
    );
}
