package fastrsc.web.map;

import fastrsc.server.GameServer;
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
        return o;
    }
}
