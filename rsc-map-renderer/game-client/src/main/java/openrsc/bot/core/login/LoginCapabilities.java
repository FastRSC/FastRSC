package openrsc.bot.core.login;

import io.netty.buffer.ByteBuf;
import openrsc.bot.core.codec.RscPackets;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.ServerRules;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.WorldProfile.Feature;
import openrsc.gamedata.defs.DoorDefs;
import openrsc.gamedata.defs.ItemDef;
import openrsc.gamedata.defs.ItemDefs;
import openrsc.gamedata.defs.NpcDefs;
import openrsc.gamedata.defs.ObjectDefs;
import openrsc.gamedata.defs.TileDefs;

/**
 * The limits block a custom client's login ends with, in the order the server reads it (LoginPacketHandler.java:510-535):
 * the highest id of each kind the client can show. fastrsc sends a client no NPC, scenery, boundary, item or worn sprite
 * past what it declares, so a client built on a world's definitions declares every id they hold.
 */
public record LoginCapabilities(
        int maxAnimationId,
        int maxItemId,
        int maxNpcId,
        int maxSceneryId,
        int maxPrayerId,
        int maxSpellId,
        int maxSkillId,
        int maxRoofId,
        int maxTextureId,
        int maxTileId,
        int maxBoundaryId,
        int maxTeleBubbleId,
        int maxProjectileSprite,
        int maxSkinColor,
        int maxHairColor,
        int maxClothingColor,
        int maxQuestId,
        int numberOfSounds,
        int maxCrownId,
        int maxDialogueOptions,
        int maxBankItems) {

    /** The 177 to 235 clients' limitations with a members bank (ClientLimitations.java:119-139). */
    public static final LoginCapabilities AUTHENTIC = new LoginCapabilities(
            228, 1289, 793, 1188, 13, 47, 17, 5, 54, 24, 213, 1, 6, 4, 9, 14, 49, 37, 0, 5,
            ServerRules.MEMBERS_BANK_CAPACITY);

    /** Client_Base's skills before the world's own (mudclient.java:18022-18040). */
    private static final int BASE_SKILLS = 18;

    /** The world's limits, as Client_Base declares its own (mudclient.java:15028-15052). */
    public static LoginCapabilities of(ServerData serverData) {
        return of(
                serverData.world(),
                serverData.itemDefs(),
                serverData.npcDefs(),
                serverData.objectDefs(),
                serverData.doorDefs(),
                serverData.tileDefs());
    }

    /**
     * {@link #of(ServerData)} from its parts: items, NPCs, scenery, boundaries, tiles and worn sprites to the last the
     * definitions hold, past a world's {@code restrict_item_id} and {@code restrict_scenery_id} as Client_Base's reach
     * past them, and a bank of any size (BankInterface.java:641-649). The rest are Client_Base's on every world: its
     * prayers (EntityHandler.java:183-212), spells (:4875-5176), roofs (:242-249), textures (:251-311), projectiles
     * (:345-424) and crowns (:505-511), its menu options, colours, quest names and teleport bubbles (mudclient.java:132-167,
     * :601, :656), and the authentic 37 sounds (ClientLimitations.java:6).
     */
    public static LoginCapabilities of(
            WorldProfile world, ItemDefs items, NpcDefs npcs, ObjectDefs scenery, DoorDefs doors, TileDefs tiles) {
        int skills = BASE_SKILLS + (world.has(Feature.RUNECRAFT) ? 1 : 0) + (world.has(Feature.HARVESTING) ? 1 : 0);
        return new LoginCapabilities(
                highestWornSprite(items),
                items.size() - 1,
                npcs.size() - 1,
                scenery.size() - 1,
                13,
                47,
                skills - 1,
                5,
                54,
                tiles.size() - 1,
                doors.size() - 1,
                1,
                6,
                42,
                9,
                14,
                99,
                37,
                4,
                20,
                Integer.MAX_VALUE);
    }

    /**
     * The highest sprite index an item puts on its wearer, as Client_Base declares its sprites less one: an appearance id
     * is the sprite's index plus one, 0 for none.
     */
    private static int highestWornSprite(ItemDefs items) {
        int highest = 0;
        for (int id = 0; id < items.size(); id++) {
            ItemDef d = items.get(id);
            if (d != null) {
                highest = Math.max(highest, d.appearanceId());
            }
        }
        return highest - 1;
    }

    /** The block, then the map hash and a desktop client's Android flag. */
    public void write(ByteBuf b, String mapHash) {
        b.writeShort(maxAnimationId);
        b.writeInt(maxItemId);
        b.writeInt(maxNpcId);
        b.writeInt(maxSceneryId);
        b.writeShort(maxPrayerId);
        b.writeShort(maxSpellId);
        b.writeByte(maxSkillId);
        b.writeShort(maxRoofId);
        b.writeShort(maxTextureId);
        b.writeShort(maxTileId);
        b.writeInt(maxBoundaryId);
        b.writeByte(maxTeleBubbleId);
        b.writeShort(maxProjectileSprite);
        b.writeInt(maxSkinColor);
        b.writeInt(maxHairColor);
        b.writeInt(maxClothingColor);
        b.writeShort(maxQuestId);
        b.writeInt(numberOfSounds);
        b.writeByte(maxCrownId);
        b.writeByte(maxDialogueOptions);
        b.writeInt(maxBankItems);
        RscPackets.writeNlString(b, mapHash);
        b.writeByte(0);
    }
}
