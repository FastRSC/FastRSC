package fastrsc.server.player;

import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;

/**
 * What a new player sends before it plays: the appearance it picked ({@code PlayerAppearanceUpdater},
 * handlers/PlayerAppearanceUpdater.java) and the tutorial skip ({@code TutorialHandler},
 * {@code Player.skipTutorial}, Player.java:4105-4139).
 */
final class NewPlayer {

    /** {@code PlayerAppearance}'s head and body sprites a player may pick (PlayerAppearance.java:22-23). */
    private static final int[] HEAD_SPRITES = {1, 4, 6, 7, 8};
    private static final int[] BODY_SPRITES = {2, 5};
    /** {@code playerSkinColors}' length (PlayerAppearance.java:25-55). */
    private static final int SKIN_COLOURS = 43;

    private final GameWorld world;
    private final WorldEntry entry;
    private final Items items;
    /** The friend lists, for the global friend; set by {@link Packets} once they exist. */
    Friends friends;

    NewPlayer(GameWorld world, WorldEntry entry, Items items) {
        this.world = world;
        this.entry = entry;
        this.items = items;
    }

    /**
     * {@code PlayerAppearanceUpdater.process} (PlayerAppearanceUpdater.java:16-128): taken only while the screen is open; a bearded lady opens it
     * again; the worn sprites that showed the old head, body and legs show the new ones; on a first login
     * the iron man mode and one-experience choice where the world lets the player make them.
     */
    void appearance(Player p, fastrsc.server.protocol.Inbound.PlayerAppearance b) {
        if (!p.changingAppearance) {
            return;
        }
        int headRestrictions = b.headRestrictions();
        int headType = b.headType();
        int bodyType = b.bodyType();
        if (!world.config.client().allowBeardedLadies() && headType == 6 && bodyType == 4) {
            entry.sendAppearanceScreen(p);
            return;
        }
        boolean tutorialAppearance = p.cache.remove("tutorial_appearance") != null;
        p.changingAppearance = false;
        if (b.mustEqual2() != 2) {
            return;
        }
        int hairColour = b.hairColour();
        int topColour = b.topColour();
        int trouserColour = b.trouserColour();
        int skinColour = b.skinColour();
        int ironmanMode = b.ironmanMode();
        int isOneXp = b.isOneXp();
        int headSprite = headType + 1;
        int bodySprite = bodyType + 1;
        if (!valid(p, hairColour, topColour, trouserColour, skinColour, headSprite, bodySprite)) {
            return;
        }
        p.male = headRestrictions == 1;
        if (p.male) {
            takeOffFemaleOnlyTop(p);
        }
        int[] oldAppearance = sprites(p.headSprite, p.bodySprite);
        // A new appearance object, impersonating nothing (PlayerAppearanceUpdater.java:62-63, :95).
        p.impersonation = new Player.Impersonation();
        p.hairColour = hairColour;
        p.topColour = topColour;
        p.trouserColour = trouserColour;
        p.skinColour = skinColour;
        p.headSprite = headSprite;
        p.bodySprite = bodySprite;
        int[] newAppearance = sprites(headSprite, bodySprite);
        for (int i = 0; i < 12; i++) {
            if (p.wornItems[i] == oldAppearance[i]) {
                // Player.updateWornItems(index, id) (Player.java:3012-3028), with no morph worn.
                p.wornItems[i] = newAppearance[i];
                p.appearanceChanged = true;
            }
        }
        if (p.lastLogin == 0L || tutorialAppearance) {
            if (world.config.retro().usesClasses() || world.config.retro().usesPkMode()) {
                throw new UnsupportedOperationException("a first appearance's class or PK mode is not modelled");
            }
            if (world.config.game().characterCreationMode() == 1) {
                p.ironMan = ironmanMode;
                // Player.setOneXp (Player.java:488-494).
                if (p.cache.containsKey("onexp_mode") && isOneXp != 1) {
                    p.cache.remove("onexp_mode");
                } else if (!p.cache.containsKey("onexp_mode") && isOneXp == 1) {
                    p.cache.put("onexp_mode", true);
                }
            }
        }
    }

    /** {@code PlayerAppearance.getSprites} (PlayerAppearance.java:112-114). */
    private static int[] sprites(int head, int body) {
        return new int[] {head, body, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0};
    }

    /** {@code PlayerAppearance.isValid} (PlayerAppearance.java:141-162), for a logged-in player. */
    private static boolean valid(Player p, int hair, int top, int trouser, int skin, int head, int body) {
        if (!contains(HEAD_SPRITES, head) || !contains(BODY_SPRITES, body)) {
            return false;
        }
        if (hair < 0 || top < 0 || trouser < 0 || skin < 0) {
            return false;
        }
        if (skin > 4) {
            if (skin >= SKIN_COLOURS) {
                return false;
            }
            return p.unlockedSkinColours[skin];
        }
        return hair <= 9 && top <= 14 && trouser <= 14;
    }

    /**
     * A man's female-only top comes off (PlayerAppearanceUpdater.java:71-90): the equipment tab's body slot to the
     * inventory, or to the bank when that refuses, then the stats and the slot sent whether or not it moved; without
     * the tab the first such wielded body in the inventory, and its slot sent.
     */
    private void takeOffFemaleOnlyTop(Player p) {
        var defs = world.image.definitions();
        if (world.config.custom().wantEquipmentTab()) {
            Item top = p.equipment[1];
            if (top != null && defs.item(top.id).isFemaleOnly()) {
                if (!items.unequip(p, top, Items.Source.EQUIPMENT, true, false)) {
                    // The bank is the last place for it; the slot is sent either way (PlayerAppearanceUpdater.java:75).
                    var _ = items.unequip(p, top, Items.Source.BANK, true, false);
                }
                p.send(entry.equipmentStats(p));
                items.sendEquipmentSlot(p, 1);
            }
            return;
        }
        for (int slot = 0; slot < p.inventory.size(); slot++) {
            Item i = p.inventory.get(slot);
            var d = defs.item(i.id);
            if (d.isWearable() && d.wornItemIndex() == 1 && i.wielded && d.isFemaleOnly()) {
                var _ = items.unequip(p, i, Items.Source.INVENTORY, true, false);
                items.sendInventoryUpdateItem(p, slot);
                break;
            }
        }
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }

    /**
     * {@code Player.skipTutorial} (Player.java:4105-4139): off tutorial island to where players respawn,
     * the line, the tutorial flag cleared, and fifteen seconds on the "TellAboutGlobalChat" event.
     */
    void skipTutorial(Player p) {
        if (!p.inBounds(190, 720, 240, 770) || !world.showTutorialSkipOption.getAsBoolean()) {
            return;
        }
        if (p.inCombat()) {
            Items.message(p, "You cannot do that whilst fighting!");
            return;
        }
        if (p.busy) {
            return;
        }
        p.cache.remove("tutorial");
        teleport(p, world.config.custom().respawnLocationX(), world.config.custom().respawnLocationY());
        if (world.config.custom().skipTutorialGivesItems()) {
            throw new fastrsc.server.Unreachable("skip_tutorial_gives_items is refused at a live boot (UnsupportedSettings)");
        }
        Items.message(p, "Skipped tutorial, welcome to Lumbridge");
        p.send(new fastrsc.server.protocol.Outbound.OnTutorial(p.inBounds(190, 720, 240, 770) && world.showTutorialSkipOption.getAsBoolean()));
        // A DelayedEvent of no one's: 15 s as ticks rounded up (DelayedEvent.java:15-17).
        long ticks = (int) Math.ceil(15000.0 / world.gameTick);
        world.events.add(new fastrsc.server.event.WorldEvent("TellAboutGlobalChat", ticks, () -> tellAboutGlobalChat(p)));
    }

    /**
     * {@code Social.messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat} (Social.java:206-227), on the
     * player object that skipped: one who has since logged out gets nothing that reaches a client.
     */
    private void tellAboutGlobalChat(Player p) {
        var custom = world.config.custom();
        var game = world.config.game();
        if (!custom.wantGlobalChat() && !custom.wantGlobalFriend()) {
            return;
        }
        if (p.totalLevel() < game.globalMessageReadingTotalLevelReq()) {
            return;
        }
        if (!p.loggedIn || p.removed) {
            return;
        }
        if (!custom.wantGlobalFriend()) {
            if (p.totalLevel() >= game.globalMessageTotalLevelReq()) {
                Items.message(p, "@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.");
            } else {
                Items.message(p, "@whi@Once you reach a skill total of " + game.globalMessageReadingTotalLevelReq() + ",");
                Items.message(p, "you will be able to use the @gre@::g@whi@ command to send a message to everyone on the server.");
            }
            return;
        }
        friends.addGlobalFriend(p, true);
    }

    /** {@code Player.teleport(x, y, false)} (Player.java:2932-2950), out of combat. */
    private void teleport(Player p, int x, int y) {
        Walking.morphWalk(world, p, x, y);
        p.appearanceChanged = true;
        p.teleporting = true;
        p.x = x;
        p.y = y;
        p.lastMoved = world.gameTime();
        world.regions.moved(p);
        Walking.reset(world, p);
        entry.sendWorldInfo(p);
    }
}
