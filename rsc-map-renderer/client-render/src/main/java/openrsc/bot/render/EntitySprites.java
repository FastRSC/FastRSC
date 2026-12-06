package openrsc.bot.render;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.ItemDef;
import com.openrsc.client.entityhandling.defs.NPCDef;
import com.openrsc.client.entityhandling.defs.extras.AnimationDef;
import com.openrsc.client.model.Sprite;
import java.util.ArrayList;
import java.util.List;
import orsc.graphics.two.Fonts;
import orsc.graphics.two.HeadlessSurface;

/**
 * The players, NPCs and ground items of one frame, painted as the client paints its scene sprites: a player's or NPC's
 * worn layers in the order its facing asks for, recoloured, in the walk-cycle frame its step frame picks, a fighter in
 * the frame of its combat stance the client's frame counter picks, an item's picture; and what the client draws over
 * them ({@link Overhead}): a hit splat with the sprite and a player's skull, then, once the scene is drawn ({@link
 * #drawOverlay}), the lines over heads, the action bubbles and the hits bars; and the projectiles in flight, each its
 * sprite, and the teleport bubbles, each a disc. Ids follow the client's: projectiles from 3160 plus the sprite, players
 * from 5000, NPCs from 20000, items from 40000 plus the item id, teleport bubbles from 50000.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6632">mudclient.drawPlayer</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6381">mudclient.drawNPC</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6116">mudclient.drawItemAt</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L2750">mudclient.drawCharacterOverlay</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/two/MudClientGraphics.java#L18-L45">MudClientGraphics.drawEntity</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L7086">mudclient.drawTeleportBubble</a>
 */
final class EntitySprites implements HeadlessSurface.EntityPainter {

    /** The client's projectile sprites, {@code mudclient.spriteProjectile} (mudclient.java:64): seven of them. */
    static final int PROJECTILE = 3160;

    static final int PROJECTILES = 7;
    static final int PLAYER = 5000;
    static final int NPC = 20000;
    static final int ITEM = 40000;
    static final int TELEPORT = 50000;

    /**
     * A player's look: the 12 worn layers' animation ids plus one (0 for none), and its colours' indices; its facing,
     * its step frame ({@link MobGait#stepFrame}) and what goes over it.
     */
    record Player(int[] layers, int hair, int top, int bottom, int skin, int dir, int stepFrame, Overhead over) {}

    record Npc(int id, int dir, int stepFrame, Overhead over) {}

    /** The client's frames of a walk's four steps and of the two combat stances' eight (mudclient.java:98-99, 398). */
    private static final int[] WALK = {0, 1, 2, 1};

    private static final int[] COMBAT_A = {0, 1, 2, 1, 0, 0, 0, 0};
    private static final int[] COMBAT_B = {0, 0, 0, 0, 0, 1, 2, 1};
    /** The client's media sprites (mudclient.java:61, 14360-14366) and their custom sprites' places (EntityHandler.java:431-441). */
    private static final int SPRITE_MEDIA = 2000;

    private static final int CLIPPING = SPRITE_MEDIA + 9;
    private static final int DAMAGE_GIVEN = SPRITE_MEDIA + 11;
    private static final int DAMAGE_TAKEN = SPRITE_MEDIA + 12;
    private static final int SKULL = SPRITE_MEDIA + 13;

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
    /** The teleport bubbles: each one's kind (0 a teleport, 1 a telegrab) and its frames shown so far, 0 to 50. */
    final List<int[]> teleports = new ArrayList<>();
    /** The camera's yaw in 256ths of a turn, which turns the sprites' facings. */
    int cameraRotation;
    /** The client's frame counter, which picks a fighter's frame of its stance. */
    int frameCounter;
    /** The lines over heads, the bubbles and the bars the frame's sprites asked for, in the order they were drawn. */
    private final List<Dialog> dialogs = new ArrayList<>();

    private final List<int[]> bubbles = new ArrayList<>();
    private final List<int[]> bars = new ArrayList<>();

    private record Dialog(String text, int x, int y, int halfWidth, int height) {}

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
        load(surface, CLIPPING, 1);
        load(surface, DAMAGE_GIVEN, 3);
        load(surface, PROJECTILE, PROJECTILES);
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
        teleports.clear();
        beginFrame();
    }

    /** Forgets what the last frame drew over its sprites. */
    void beginFrame() {
        dialogs.clear();
        bubbles.clear();
        bars.clear();
    }

    /** A GUI sprite: the media sprite {@code media} from the authentic archive, else the custom one at {@code location}. */
    private Sprite gui(HeadlessSurface surface, int media, String location) {
        if (firstFrame == null) {
            return surface.spriteSelectCustomLoc(location);
        }
        return media < surface.sprites.length ? surface.sprites[media] : null;
    }

    @Override
    public void drawEntity(
            HeadlessSurface surface, int id, int x, int y, int width, int height, int overlayMovement, int skew) {
        if (id >= TELEPORT) {
            teleport(surface, teleports.get(id - TELEPORT), x, y, width, height);
        } else if (id >= ITEM) {
            item(surface, id - ITEM, x, y, width, height);
        } else if (id >= NPC) {
            npc(surface, npcs.get(id - NPC), x, y, width, height, overlayMovement, skew);
        } else if (id >= PLAYER) {
            player(surface, players.get(id - PLAYER), x, y, width, height, overlayMovement, skew);
        } else if (id >= PROJECTILE && id < PROJECTILE + PROJECTILES) {
            Sprite sprite = gui(surface, id, "projectiles:" + (id - PROJECTILE));
            if (sprite != null && width > 0 && height > 0) {
                surface.drawSprite(sprite, x, y, width, height, 5924);
            }
        }
    }

    /**
     * A teleport bubble, a disc fading as it grows: a teleport's blue to white, 20 px and 2 more a frame, a telegrab's
     * red to white, 10 px and 1 more a frame (mudclient.java:7086-7111). A pixel no polygon drew
     * ({@link WorldRenderer#SENTINEL}) stays undrawn: the renderer's inpainting fills a gap from the disc round it, and
     * its backdrop the void.
     */
    private static void teleport(HeadlessSurface surface, int[] bubble, int x, int y, int width, int height) {
        int type = bubble[0];
        int time = bubble[1];
        int alpha = 255 - time * 5;
        int cx = x + width / 2;
        int cy = y + height / 2;
        int radius = type == 0 ? 20 + time * 2 : time + 10;
        int[] px = surface.pixelData;
        int w = surface.width2;
        int x0 = Math.max(0, cx - radius);
        int x1 = Math.min(w - 1, cx + radius);
        int y0 = Math.max(0, cy - radius);
        int y1 = Math.min(px.length / w - 1, cy + radius);
        java.util.BitSet undrawn = new java.util.BitSet();
        for (int py = y0; py <= y1; py++) {
            for (int col = x0; col <= x1; col++) {
                if (px[py * w + col] == WorldRenderer.SENTINEL) {
                    undrawn.set(py * w + col);
                }
            }
        }
        if (type == 0) {
            surface.drawCircle(x + width / 2, height / 2 + y, 20 + time * 2, 255 + time * 1280, alpha);
        }
        if (type == 1) {
            surface.drawCircle(x + width / 2, y + height / 2, time + 10, 0xFF0000 + time * 1280, alpha);
        }
        for (int i = undrawn.nextSetBit(0); i >= 0; i = undrawn.nextSetBit(i + 1)) {
            px[i] = WorldRenderer.SENTINEL;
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
        int frame = WALK[npc.stepFrame() / Math.max(1, def.getWalkModel()) % 4] + actual * 3;
        if (npc.dir() == 8) {
            mirror = false;
            actual = 5;
            order = 2;
            x -= overlayMovement * def.getCombatSprite() / 100;
            frame = actual * 3 + COMBAT_A[frameCounter / Math.max(1, def.getCombatModel() - 1) % 8];
        } else if (npc.dir() == 9) {
            mirror = true;
            actual = 5;
            order = 2;
            x += def.getCombatSprite() * overlayMovement / 100;
            frame = COMBAT_B[frameCounter / Math.max(1, def.getCombatModel()) % 8] + actual * 3;
        }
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
        Overhead over = npc.over();
        dialog(surface, over, x + width / 2, y);
        int fighting = npc.dir() == 9 ? 1 : npc.dir() == 8 ? -1 : 0;
        if (over.healthStep() >= 0) {
            bars.add(new int[] {width / 2 + x + fighting * overlayMovement * 20 / 100, y, over.healthStep()});
        }
        if (over.damage() >= 0) {
            int at = x + fighting * overlayMovement * 10 / 100;
            splat(
                    surface,
                    gui(surface, DAMAGE_TAKEN, "GUI:9"),
                    at - (12 - width / 2),
                    y + height / 2 - 12,
                    over.damage(),
                    width / 2 - 1 + at,
                    5 + y + height / 2);
        }
    }

    private void player(
            HeadlessSurface surface, Player p, int x, int y, int width, int height, int overlayMovement, int skew) {
        int wanted = ((p.dir() & 7) + (cameraRotation + 16) / 32) & 7;
        boolean mirror = wanted >= 5;
        int actual = mirror ? 8 - wanted : wanted;
        int frame = WALK[p.stepFrame() / 6 % 4] + actual * 3;
        if (p.dir() == 9) {
            wanted = 2;
            actual = 5;
            x += overlayMovement * 5 / 100;
            mirror = true;
            frame = COMBAT_B[frameCounter / 6 % 8] + actual * 3;
        } else if (p.dir() == 8) {
            x -= overlayMovement * 5 / 100;
            actual = 5;
            mirror = false;
            wanted = 2;
            frame = COMBAT_A[frameCounter / 5 % 8] + actual * 3;
        }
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
                    variant = actual * 3 + WALK[(p.stepFrame() / 6 + 2) % 4];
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
        Overhead over = p.over();
        dialog(surface, over, width / 2 + x, y);
        if (over.bubbleItem() >= 0) {
            bubbles.add(new int[] {x + width / 2, y, overlayMovement, over.bubbleItem()});
        }
        int fighting = p.dir() == 9 ? 1 : p.dir() == 8 ? -1 : 0;
        if (over.healthStep() >= 0) {
            bars.add(new int[] {width / 2 + x + fighting * overlayMovement * 20 / 100, y, over.healthStep()});
        }
        if (over.damage() >= 0) {
            int at = x + fighting * overlayMovement * 10 / 100;
            splat(
                    surface,
                    gui(surface, DAMAGE_GIVEN, "GUI:8"),
                    width / 2 + at - 12,
                    height / 2 + (y - 12),
                    over.damage(),
                    width / 2 + (at - 1),
                    height / 2 + y + 5);
        }
        if (over.skull() != 0 && over.bubbleItem() < 0) {
            skull(
                    surface,
                    over.skull(),
                    skew + x + width / 2 + fighting * overlayMovement * 20 / 100,
                    y,
                    overlayMovement);
        }
    }

    /**
     * A player's skull over its head, sized to the player and moved with it in a fight; a skull of 2 in red
     * (mudclient.java:6822-6853).
     */
    private void skull(HeadlessSurface surface, int skull, int skullX, int y, int overlayMovement) {
        Sprite sprite = gui(surface, SKULL, "GUI:10");
        int destWidth = overlayMovement * 16 / 100;
        int destHeight = overlayMovement * 16 / 100;
        if (sprite == null || destWidth <= 0 || destHeight <= 0) {
            return;
        }
        int at = y - destHeight / 2 - overlayMovement * 10 / 100;
        if (skull == 1) {
            surface.drawSprite(sprite, skullX - destWidth / 2, at, destWidth, destHeight, 5924);
        } else if (skull == 2) {
            surface.drawSpriteClipping(
                    sprite, skullX - destWidth / 2, at, destWidth, destHeight, 0xFF0000, 0, 0, false, 0, 0);
        }
    }

    /** The line over a head, kept for the overlay at {@code x, y}, as wide as the client lays it out (mudclient.java:6762-6773). */
    private void dialog(HeadlessSurface surface, Overhead over, int x, int y) {
        if (over.message() == null || !Fonts.loaded()) {
            return;
        }
        int wide = surface.stringWidth(1, over.message());
        dialogs.add(new Dialog(over.message(), x, y, Math.min(150, wide / 2), wide / 300 * surface.fontHeight(1)));
    }

    /** A hit splat: its sprite, and the damage in white over it (mudclient.java:6816-6819, 6602-6605). */
    private static void splat(HeadlessSurface surface, Sprite sprite, int x, int y, int damage, int textX, int textY) {
        if (sprite != null) {
            surface.drawSprite(sprite, x, y);
        }
        if (Fonts.loaded()) {
            surface.drawColoredStringCentered(textX, String.valueOf(damage), 0xFFFFFF, 3, textY);
        }
    }

    /**
     * What the client draws over the scene once it is drawn: each line over a head, moved up above any it would overlap
     * that was laid out before it, in yellow and wrapped at 300 px; each action bubble, its item on the clipping
     * sprite; each hits bar, green for its steps and red for the rest of its 30 (mudclient.java:2750-2812).
     */
    void drawOverlay(HeadlessSurface surface) {
        int minLineHeight = surface.fontHeight(1);
        int[] laidY = new int[dialogs.size()];
        for (int i = 0; i < dialogs.size(); ++i) {
            Dialog d = dialogs.get(i);
            int y = d.y();
            boolean collided = true;
            while (collided) {
                collided = false;
                for (int j = 0; j < i; ++j) {
                    Dialog o = dialogs.get(j);
                    if (laidY[j] - minLineHeight < y + d.height()
                            && y - minLineHeight < laidY[j] + o.height()
                            && o.x() + o.halfWidth() > d.x() - d.halfWidth()
                            && d.halfWidth() + d.x() > o.x() - o.halfWidth()
                            && laidY[j] - d.height() - minLineHeight < y) {
                        y = laidY[j] - (minLineHeight + d.height());
                        collided = true;
                    }
                }
            }
            laidY[i] = y;
            surface.drawWrappedCenteredString(
                    d.text(), d.x(), y, 300, 1, 0xFFFF00, defs.config.S_WANT_FIXED_OVERHEAD_CHAT);
        }
        Sprite clipping = gui(surface, CLIPPING, "clipping:0");
        for (int[] b : bubbles) {
            int centerX = b[0];
            int scale = b[2];
            ItemDef def = defs.getItemDef(b[3]);
            int width = scale * 39 / 100;
            int offsetY = scale * 27 / 100;
            int centerY = b[1] - offsetY;
            if (clipping != null && width > 0 && offsetY > 0) {
                surface.spriteClipping(clipping, offsetY, centerX - width / 2, width, centerY, 85);
            }
            Sprite picture = def == null ? null : picture(surface, def);
            int w = scale * 36 / 100;
            int h = scale * 24 / 100;
            if (picture != null && w > 0 && h > 0) {
                surface.drawSpriteClipping(
                        picture,
                        centerX - w / 2,
                        centerY - h / 2 + offsetY / 2,
                        w,
                        h,
                        def.getPictureMask(),
                        0,
                        def.getBlueMask(),
                        false,
                        0,
                        1);
            }
        }
        for (int[] bar : bars) {
            int x = bar[0];
            int y = bar[1];
            int step = bar[2];
            surface.drawBoxAlpha(x - 15, y - 3, step, 5, 0x00FF00, 192);
            surface.drawBoxAlpha(step - 15 + x, y - 3, 30 - step, 5, 0xFF0000, 192);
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
