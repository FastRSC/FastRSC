package fastrsc.server.protocol;

import fastrsc.world.config.ServerConfig;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * The flags of a world's config that the custom client draws and sends by, as its config packet ({@link ServerConfigs})
 * gives them to it, by the names the site's stock game GUI reads them by (web/frontend's {@code ClientFlags}).
 */
public final class ClientFlags {

    private ClientFlags() {}

    /** The flags, in the GUI's order: booleans, numbers and the server's name. */
    public static Map<String, Object> of(ServerConfig c) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("equipmentTab", c.custom().wantEquipmentTab());
        o.put("certAsNotes", c.bank().wantCertAsNotes());
        o.put("expInfo", c.custom().wantExpInfo());
        o.put("fatigue", c.game().wantFatigue());
        o.put("runecraft", c.custom().wantRunecraft());
        o.put("harvesting", c.custom().wantHarvesting());
        o.put("levelLimit", c.game().playerLevelLimit());
        o.put("questStartedIndicator", c.client().wantQuestStartedIndicator());
        o.put("featuresSleep", c.game().featuresSleep());
        o.put("dropX", c.custom().wantDropX());
        o.put("bankNotes", c.bank().wantBankNotes());
        o.put("customBanks", c.bank().wantCustomBanks());
        o.put("membersWorld", c.game().memberWorld());
        o.put("customLandscape", c.custom().wantCustomLandscape());
        o.put("rightClickBank", c.bank().rightClickBank());
        o.put("rightClickTrade", c.bank().rightClickTrade());
        o.put("spawnAuctionNpcs", c.custom().spawnAuctionNpcs());
        o.put("openpkPoints", c.custom().wantOpenpkPoints());
        o.put("improvedItemObjectNames", c.custom().improvedItemObjectNames());
        o.put("leftclickWebs", c.custom().wantLeftclickWebs());
        o.put("batchProgression", c.custom().batchProgression());
        o.put("clans", c.custom().wantClans());
        o.put("keyboardShortcuts", c.custom().wantKeyboardShortcuts());
        o.put("sideMenuToggle", c.custom().sideMenuToggle());
        o.put("authenticSettings", authenticSettings(c));
        o.put("fps", c.client().fps());
        o.put("movePerFrame", ServerConfigs.stepsPerFrame(c));
        o.put("customRankDisplay", c.custom().wantCustomRankDisplay());
        o.put("serverName", c.game().serverName());
        // The custom options panel's rows (PacketHandler.java:1240-1326).
        o.put("customUi", c.custom().wantCustomUi());
        o.put("experienceDropsToggle", c.client().experienceDropsToggle());
        o.put("npcKillCounters", c.client().npcKillCounters());
        o.put("showRoofToggle", c.client().showRoofToggle());
        o.put("fogToggle", c.client().fogToggle());
        o.put("undergroundFlickerToggle", c.client().showUndergroundFlickerToggle());
        o.put("groundItemToggle", c.client().groundItemToggle());
        o.put("groundItemNames", c.client().groundItemNames());
        o.put("autoMessageSwitchToggle", c.custom().autoMessageSwitchToggle());
        o.put("killFeed", c.custom().wantKillFeed());
        o.put("combatStyleToggle", c.client().menuCombatStyleToggle());
        o.put("fightmodeSelectorToggle", c.client().fightmodeSelectorToggle());
        o.put("experienceCounterToggle", c.client().experienceCounterToggle());
        o.put("inventoryCountToggle", c.custom().inventoryCountToggle());
        o.put("hideLoginBox", c.custom().hideLoginBoxToggle());
        o.put("floatingNametags", c.custom().showFloatingNametags());
        o.put("natureRuneProtection", c.client().wantNatureRuneProtection());
        o.put("globalFriend", c.custom().wantGlobalFriend());
        o.put("globalChat", c.custom().wantGlobalChat());
        o.put("playerCommands", c.custom().playerCommands());
        o.put("parties", c.party().wantParties());
        return o;
    }

    /**
     * The client's authenticSettings from the flags the config packet sends (PacketHandler.java:1329-1341), but for
     * isAndroid(), which the page's touch is.
     */
    public static boolean authenticSettings(ServerConfig c) {
        ServerConfig.Client cl = c.client();
        ServerConfig.Custom cu = c.custom();
        return !(cu.wantClans() || cu.wantKillFeed()
                || cl.fogToggle() || cl.groundItemToggle()
                || cu.autoMessageSwitchToggle() || cu.batchProgression()
                || cu.sideMenuToggle() || cu.inventoryCountToggle()
                || cl.menuCombatStyleToggle() || cl.showUndergroundFlickerToggle()
                || cl.fightmodeSelectorToggle() || cl.showRoofToggle()
                || cl.experienceCounterToggle() || cu.wantGlobalChat()
                || cl.experienceDropsToggle() || cl.itemsOnDeathMenu()
                || cu.hideLoginBoxToggle() || cu.wantGlobalFriend()
                || cl.groundItemNames()
                || cl.wantNatureRuneProtection());
    }

    /** {@link #of} as a JSON object. */
    public static String json(ServerConfig c) {
        StringBuilder out = new StringBuilder("{");
        for (Map.Entry<String, Object> e : of(c).entrySet()) {
            if (out.length() > 1) {
                out.append(',');
            }
            out.append('"').append(e.getKey()).append("\":");
            Object v = e.getValue();
            if (v instanceof String text) {
                out.append('"');
                for (char ch : text.toCharArray()) {
                    if (ch == '"' || ch == '\\') {
                        out.append('\\');
                    }
                    out.append(ch < 0x20 ? ' ' : ch);
                }
                out.append('"');
            } else {
                out.append(v);
            }
        }
        return out.append('}').toString();
    }
}
