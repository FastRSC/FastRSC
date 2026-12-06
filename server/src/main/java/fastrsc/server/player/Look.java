package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.util.Arrays;
import java.util.List;

/**
 * What a player looks like as its appearance block and the world feed show it: the {@link #SPRITES} sprites shown
 * ({@code Player.wornItems}), then the hair, top, trouser and skin colours. A look is kept in an int array in that order,
 * {@link #LENGTH} long; {@link #token} is the renderer's appearance token of one.
 */
public final class Look {

    public static final int SPRITES = Player.WORN_SLOTS;
    public static final int LENGTH = SPRITES + 4;

    private Look() {}

    /** {@code PlayerAppearance.getSprites} (PlayerAppearance.java): head, body, the legs' 3, the rest nothing. */
    public static void base(int[] worn, int headSprite, int bodySprite) {
        Arrays.fill(worn, 0, SPRITES, 0);
        worn[0] = headSprite;
        worn[1] = bodySprite;
        worn[2] = 3;
    }

    /** {@code p}'s look as the world shows it now: its sprites and the colours its appearance block shows. */
    public static void of(Player p, int[] into, int at) {
        System.arraycopy(p.wornItems, 0, into, at, SPRITES);
        into[at + SPRITES] = p.shownHairColour();
        into[at + SPRITES + 1] = p.shownTopColour();
        into[at + SPRITES + 2] = p.shownTrouserColour();
        into[at + SPRITES + 3] = p.shownSkinColour(Integer.MAX_VALUE);
    }

    /**
     * The renderer's appearance token ({@code Appearance.token}) of the look at {@code at}: the sprites comma-separated,
     * left out where {@code sprites} is false, then {@code |hair,top,trousers,skin}.
     */
    public static String token(int[] look, int at, boolean sprites) {
        StringBuilder sb = new StringBuilder(64);
        if (sprites) {
            for (int s = 0; s < SPRITES; s++) {
                if (s > 0) {
                    sb.append(',');
                }
                sb.append(look[at + s]);
            }
        }
        int c = at + SPRITES;
        return sb.append('|').append(look[c]).append(',').append(look[c + 1]).append(',').append(look[c + 2]).append(',')
                .append(look[c + 3]).toString();
    }

    /**
     * A realm's rules of what a stored character shows: its item definitions, {@code want_equipment_tab} and
     * {@code want_custom_sprites}.
     */
    public record Rules(Definitions defs, boolean equipmentTab, boolean customSprites) {

        /** The look a world gives the stored character as it loads it: its appearance, then what it wears. */
        public int[] stored(CharacterRow.Appearance a, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> equipment) {
            int[] look = new int[LENGTH];
            base(look, a.headSprite(), a.bodySprite());
            wear(look, inventory, equipment);
            look[SPRITES] = a.hairColour();
            look[SPRITES + 1] = a.topColour();
            look[SPRITES + 2] = a.trouserColour();
            look[SPRITES + 3] = a.skinColour();
            return look;
        }

        /**
         * {@code PlayerService.loadPlayerInventory} and {@code loadPlayerEquipment}'s worn items (PlayerService.java:225-291)
         * on {@code worn}'s sprites: a wielded item shows, from the inventory on a world without the equipment tab
         * (Inventory.java:45-60), from the tab on one with it. A worn item of a morph's appearance hides every other, and
         * is put on last (PlayerService.java:252-281).
         */
        public void wear(int[] worn, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> equipment) {
            if (!equipmentTab) {
                for (CharacterRow.Slot s : inventory) {
                    ItemDef d = defs.item(s.id());
                    if (s.wielded() && d != null && d.isWearable()) {
                        wear(worn, d);
                    }
                }
                return;
            }
            ItemDef morph = null;
            for (CharacterRow.Slot s : equipment) {
                ItemDef d = defs.item(s.id());
                if (Items.morphAppearance(d.appearanceId())) {
                    morph = d;
                }
            }
            for (CharacterRow.Slot s : equipment) {
                ItemDef d = defs.item(s.id());
                if (d.isWearable() && morph == null && d.wornItemIndex() < 12) {
                    wear(worn, d);
                }
            }
            if (morph != null) {
                wear(worn, morph);
            }
        }

        /**
         * {@code Player.updateWornItems(position, appearance, wearable, true)} (Player.java:3016-3043) while the player
         * loads, when no ring is in the tab yet, so every shown slot is allowed (Player.java:3046-3056,
         * PlayerService.java:55-56, :282): a ring of a morph's appearance clears the shown slots and is the body
         * ({@code enterMorph}, Player.java:4053-4059), and what is wielded behind it in the inventory shows over the morph.
         */
        private void wear(int[] worn, ItemDef d) {
            if (customSprites && d.wearableId() == 640) {
                worn[2] = 0;
            }
            if (d.wornItemIndex() <= 11) {
                worn[d.wornItemIndex()] = d.appearanceId();
            } else if (d.wornItemIndex() == 13) {
                // A ring with no appearance loads as wielded and what is shown stands,
                // a deliberate deviation (design §2, U162).
                if (Items.knownAppearance(d.appearanceId())) {
                    Arrays.fill(worn, 0, SPRITES, 0);
                    worn[1] = d.appearanceId();
                }
            }
        }
    }
}
