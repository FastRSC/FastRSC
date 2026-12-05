package openrsc.bot.render;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.ItemDef;
import com.openrsc.client.entityhandling.defs.NPCDef;
import com.openrsc.client.entityhandling.defs.extras.AnimationDef;
import com.openrsc.client.model.Sprite;
import java.util.ArrayList;
import java.util.List;
import orsc.graphics.two.HeadlessSurface;

/**
 * The players, NPCs and ground items of one frame, painted as the client paints its scene sprites: a player's or NPC's
 * worn layers in the order its facing asks for, recoloured, a fighter in its combat stance, an item's picture. Each
 * stands still: no walking frame, no chat, no health bar. Ids follow the client's: players from 5000, NPCs from 20000,
 * items from 40000 plus the item id.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6632">mudclient.drawPlayer</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6381">mudclient.drawNPC</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6116">mudclient.drawItemAt</a>
 */
final class EntitySprites implements HeadlessSurface.EntityPainter {

    static final int PLAYER = 5000;
    static final int NPC = 20000;
    static final int ITEM = 40000;

    /** A player's look: the 12 worn layers' animation ids plus one (0 for none), and its colours' indices. */
    record Player(int[] layers, int hair, int top, int bottom, int skin, int dir) {}

    record Npc(int id, int dir) {}

    private static final int[][] LAYER_ORDER = {
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4},
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4},
        {11, 3, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4},
        {3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {4, 3, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5},
        {11, 4, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3},
        {11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4, 3}
    };
    private static final int[] CLOTHING = {
        0xFF0000, 0xFF8000, 0xFFE000, 0xA0E000, 0x00E000, 0x008000, 0x00A080, 0x00B0FF, 0x0080FF, 0x0030F0, 0xE000E0,
        0x303030, 0x604000, 0x805000, 0xFFFFFF
    };
    private static final int[] HAIR = {
        0xFFC030, 0xFFA040, 0x805030, 0x604020, 0x303030, 0xFF6020, 0xFF4000, 0xFFFFFF, 0x00FF00, 0x00FFFF
    };
    private static final int[] SKIN = {
        0xECDED0, 0xCCB366, 0xB38C40, 0x997326, 0x906020, 0x000000, 0x000004, 0x0066FF, 0x009000, 0x3CB371, 0x55BFEE,
        0x55CFFF, 0x604020, 0x663300, 0x6F5737, 0x705010, 0x804000, 0x996633, 0x999999, 0xAC9E90, 0xDCC399, 0xDCCEA0,
        0xDCFFD0, 0xDD3040, 0xEADED2, 0xECEED0, 0xECFED0, 0xECFFD0, 0xFCEEE0, 0xFF3333, 0xFF9F55, 0xFFDED2, 0xFFFEF0,
        0xFFFFFF, 0x00A0A0, 0xFFFF00, 0xFF69B4, 0x0180A2, 0x86668E, 0x663399, 0xB5FF1D, 0xA0C0C0, 0x608080
    };

    private final EntityHandler defs;
    final List<Player> players = new ArrayList<>();
    final List<Npc> npcs = new ArrayList<>();
    /** The camera's yaw in 256ths of a turn, which turns the sprites' facings. */
    int cameraRotation;

    /** The client's sprite numbers: its items' pictures from {@code mudclient.spriteItem}. */
    private static final int SPRITE_ITEM = 2150;

    /**
     * Where each animation's frames start in the surface's sprite table, when the client draws from its authentic
     * sprite archive; null when it draws from its custom sprites.
     */
    private int[] firstFrame;

    EntitySprites(EntityHandler defs) {
        this.defs = defs;
    }

    /**
     * Loads the animations' frames and the items' pictures from the authentic sprite archive into {@code surface}'s
     * sprite table, as the client does without custom sprites (mudclient.java:14317 and 14400 at 273e630b6); the
     * sprites drawn after it are those.
     */
    void loadAuthentic(HeadlessSurface surface) {
        int count = defs.animationCount();
        int[] first = new int[count];
        int next = 0;
        next:
        for (int a = 0; a < count; a++) {
            AnimationDef anim = defs.getAnimationDef(a);
            for (int b = 0; b < a; b++) {
                if (defs.getAnimationDef(b).name.equalsIgnoreCase(anim.name)) {
                    first[a] = first[b];
                    continue next;
                }
            }
            load(surface, next, 15);
            if (anim.hasA()) {
                load(surface, next + 15, 3);
            }
            if (anim.hasF()) {
                load(surface, next + 18, 9);
            }
            first[a] = next;
            next += 27;
            if (next == 1998) {
                next = 3300;
            }
        }
        int pictures = 0;
        for (int i = 0; i < defs.itemCount(); i++) {
            pictures = Math.max(pictures, defs.getItemDef(i).spriteID + 1);
        }
        load(surface, SPRITE_ITEM, pictures);
        this.firstFrame = first;
    }

    private static void load(HeadlessSurface surface, int id, int count) {
        for (int i = id; i < id + count; i++) {
            if (!surface.loadSprite(i, "entity")) {
                throw new IllegalStateException("Cannot load sprite " + i + " from the authentic sprite archive");
            }
        }
    }

    /** Frame {@code offset} of animation {@code animId} ({@code anim}), as the client selects it (GraphicsController.java:324 at 273e630b6); null without it. */
    private Sprite frame(HeadlessSurface surface, int animId, AnimationDef anim, int offset) {
        if (firstFrame == null) {
            return surface.spriteSelectCustom(anim, offset);
        }
        // The client's definitions answer an animation they do not have with their first.
        int index = firstFrame[animId < firstFrame.length ? animId : 0] + offset;
        return index < surface.sprites.length ? surface.sprites[index] : null;
    }

    /** Item {@code def}'s picture, as the client selects it (GraphicsController.java:310 at 273e630b6); null without it. */
    private Sprite picture(HeadlessSurface surface, ItemDef def) {
        if (firstFrame == null) {
            return surface.spriteSelectCustomItem(def);
        }
        int index = SPRITE_ITEM + def.spriteID;
        return def.spriteID >= 0 && index < surface.sprites.length ? surface.sprites[index] : null;
    }

    void clear() {
        players.clear();
        npcs.clear();
    }

    @Override
    public void drawEntity(
            HeadlessSurface surface, int id, int x, int y, int width, int height, int overlayMovement, int skew) {
        if (id >= ITEM) {
            item(surface, id - ITEM, x, y, width, height);
        } else if (id >= NPC) {
            npc(surface, npcs.get(id - NPC), x, y, width, height, overlayMovement, skew);
        } else if (id >= PLAYER) {
            player(surface, players.get(id - PLAYER), x, y, width, height, overlayMovement, skew);
        }
    }

    private void item(HeadlessSurface surface, int id, int x, int y, int width, int height) {
        ItemDef def = defs.getItemDef(id);
        Sprite sprite = def == null ? null : picture(surface, def);
        if (sprite != null) {
            surface.drawSpriteClipping(
                    sprite, x, y, width, height, def.getPictureMask(), 0, def.getBlueMask(), false, 0, 1);
        }
    }

    private void npc(
            HeadlessSurface surface, Npc npc, int x, int y, int width, int height, int overlayMovement, int skew) {
        NPCDef def = defs.getNpcDef(npc.id());
        int wanted = ((npc.dir() & 7) + (cameraRotation + 16) / 32) & 7;
        boolean mirror = wanted >= 5;
        int actual = mirror ? 8 - wanted : wanted;
        int order = wanted;
        if (npc.dir() == 8) {
            mirror = false;
            actual = 5;
            order = 2;
            x -= overlayMovement * def.getCombatSprite() / 100;
        } else if (npc.dir() == 9) {
            mirror = true;
            actual = 5;
            order = 2;
            x += def.getCombatSprite() * overlayMovement / 100;
        }
        int frame = actual * 3;
        for (int lay = 0; lay < 12; lay++) {
            int animId = def.getSprite(LAYER_ORDER[order][lay]);
            if (animId < 0) {
                continue;
            }
            AnimationDef anim = defs.getAnimationDef(animId);
            if (actual == 5 && !anim.hasA()) {
                continue;
            }
            int variant = mirror && actual >= 1 && actual <= 3 && anim.hasF() ? frame + 15 : frame;
            int[] size = size(surface, animId, anim, variant, width);
            if (size == null) {
                continue;
            }
            int colour = anim.getCharColour();
            int base = 0;
            if (colour == 1) {
                base = def.getSkinColour();
                colour = def.getHairColour();
            } else if (animId >= 230 && defs.config.S_WANT_CUSTOM_SPRITES) {
                base = def.getSkinColour();
            } else if (colour == 2) {
                colour = def.getTopColour();
                base = def.getSkinColour();
            } else if (colour == 3) {
                base = def.getSkinColour();
                colour = def.getBottomColour();
            }
            surface.drawSpriteClipping(
                    frame(surface, animId, anim, variant),
                    x - (size[0] - width) / 2,
                    y,
                    size[0],
                    height,
                    colour,
                    base,
                    0,
                    mirror,
                    skew,
                    1);
        }
    }

    private void player(
            HeadlessSurface surface, Player p, int x, int y, int width, int height, int overlayMovement, int skew) {
        int wanted = ((p.dir() & 7) + (cameraRotation + 16) / 32) & 7;
        boolean mirror = wanted >= 5;
        int actual = mirror ? 8 - wanted : wanted;
        if (p.dir() == 8) {
            wanted = 2;
            actual = 5;
            mirror = false;
            x -= overlayMovement * 5 / 100;
        } else if (p.dir() == 9) {
            wanted = 2;
            actual = 5;
            mirror = true;
            x += overlayMovement * 5 / 100;
        }
        int frame = actual * 3;
        for (int lay = 0; lay < 12; lay++) {
            int slot = LAYER_ORDER[wanted][lay];
            int animId = p.layers()[slot] - 1;
            if (animId < 0) {
                continue;
            }
            AnimationDef anim = defs.getAnimationDef(animId);
            if (actual == 5 && !anim.hasA()) {
                continue;
            }
            int offX = 0;
            int offY = 0;
            int variant = frame;
            // A mirrored side view without a flipped frame shows the weapon and shield from the other side.
            if (mirror && actual >= 1 && actual <= 3) {
                if (anim.hasF()) {
                    variant = frame + 15;
                } else if (slot == 4 || slot == 3) {
                    variant = actual * 3 + 2;
                    int[][] offsets = slot == 4
                            ? new int[][] {{-22, -3}, {0, -8}, {26, -5}}
                            : new int[][] {{22, 3}, {0, 8}, {-26, 5}};
                    offX = offsets[actual - 1][0];
                    offY = offsets[actual - 1][1];
                }
            }
            Sprite sprite = frame(surface, animId, anim, variant);
            int[] size = size(surface, animId, anim, variant, width);
            if (size == null) {
                continue;
            }
            int colour = anim.getCharColour();
            if (colour == 1) {
                colour = pick(HAIR, p.hair());
            } else if (colour == 2) {
                colour = pick(CLOTHING, p.top());
            } else if (colour == 3) {
                colour = pick(CLOTHING, p.bottom());
            }
            surface.drawSpriteClipping(
                    sprite,
                    x + offX * width / sprite.getSomething1() - (size[0] - width) / 2,
                    y + offY * height / sprite.getSomething2(),
                    size[0],
                    height,
                    colour,
                    pick(SKIN, p.skin()),
                    anim.getBlueMask(),
                    mirror,
                    skew,
                    1);
        }
    }

    /** The colour at {@code index}, the first for an index outside the table. */
    private static int pick(int[] colours, int index) {
        return index >= 0 && index < colours.length ? colours[index] : colours[0];
    }

    /** A layer frame's drawn width, scaled as its first frame is to {@code width}; null without the frames. */
    private int[] size(HeadlessSurface surface, int animId, AnimationDef anim, int variant, int width) {
        Sprite sprite = frame(surface, animId, anim, variant);
        Sprite first = frame(surface, animId, anim, 0);
        if (sprite == null
                || first == null
                || sprite.getSomething1() == 0
                || sprite.getSomething2() == 0
                || first.getSomething1() == 0) {
            return null;
        }
        return new int[] {sprite.getSomething1() * width / first.getSomething1()};
    }
}
