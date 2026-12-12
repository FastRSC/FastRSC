package openrsc.maprender.bake;

import java.util.Set;
import java.util.regex.Pattern;

/**
 * An extra, smaller set of sprite sheets a realm bake writes beside its own: the item, NPC, object preview and player
 * layer atlases of just these ids, in the files and formats of the realm's.
 *
 * @param name the folder its sheets go in: lower-case letters, digits and {@code -}
 * @param items item ids
 * @param npcs NPC ids
 * @param objects scenery object ids, each previewed as {@code object-previews.json}'s row for it; an id without a row
 *     gets no preview
 * @param anims animation ids, an appearance id less one; those that are no player or equipment layer bake nothing
 */
public record SpriteSet(String name, Set<Integer> items, Set<Integer> npcs, Set<Integer> objects, Set<Integer> anims) {

    private static final Pattern NAME = Pattern.compile("[a-z0-9-]+");

    /** @throws IllegalArgumentException when {@code name} is not a folder name of that form */
    public SpriteSet {
        if (!NAME.matcher(name).matches()) {
            throw new IllegalArgumentException("a sprite set's name is [a-z0-9-]+, not \"" + name + "\"");
        }
        items = Set.copyOf(items);
        npcs = Set.copyOf(npcs);
        objects = Set.copyOf(objects);
        anims = Set.copyOf(anims);
    }
}
