package fastrsc.web.map;

import fastrsc.server.GameServer;
import fastrsc.server.protocol.ServerConfigs;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.jspecify.annotations.Nullable;

/**
 * The flags of a realm's conf that the stock game GUI on the map draws by (docs/2026-12-09-map-client.md §13.2), as the
 * server's config packet sends them to the client: {@code /api/realms}' {@code client}. Read once per realm, on its
 * first ask.
 */
final class ClientFlags {

    private final Map<String, Map<String, Object>> byRealm = new ConcurrentHashMap<>();

    /** The realm's flags, or null where the settings name no conf for it (the page then draws the client's defaults). */
    @Nullable Map<String, Object> of(MapSettings.Realm realm) {
        MapSettings.BakeInputs in = realm.bake();
        if (in.dataRoot() == null || in.realmConf() == null) {
            return null;
        }
        return byRealm.computeIfAbsent(realm.key(), k -> read(in.dataRoot(), in.realmConf()));
    }

    static Map<String, Object> read(Path dataRoot, Path realmConf) {
        Path conf = realmConf.isAbsolute() ? realmConf : dataRoot.resolve(realmConf);
        if (!Files.isRegularFile(conf)) {
            throw new IllegalStateException("the realm's conf is not there: " + conf);
        }
        ServerConfig c;
        try {
            c = ConfigParser.parse(GameServer.confs(dataRoot, conf.toString(), Map.of()), dataRoot,
                    conf.getFileName().toString());
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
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
    static boolean authenticSettings(ServerConfig c) {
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
}
