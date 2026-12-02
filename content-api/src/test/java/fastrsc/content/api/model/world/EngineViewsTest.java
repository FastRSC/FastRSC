package fastrsc.content.api.model.world;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.content.party.Party;
import fastrsc.content.api.content.party.PartyPlayer;
import fastrsc.content.api.content.party.PartyRank;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.external.ObjectHarvestingDef;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The content API's views of engine state the explorer's recordings reach: a player's party (Player.java:3618-3620,
 * content/party/Party.java) and its loot share (GroundItem.java:107-117), the world's NPC list (World.java:389-391),
 * the harvesting definitions (EntityHandler.java:952-954) and the username lookup (MySqlGameDatabase.java:605-660). On a world image of the data root's Uranium, with no server
 * around it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class EngineViewsTest {

    @Test
    void a_party_is_one_view_over_the_engines_and_its_loot_share_is_the_engines() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        Player leader = new Player("Leader", 101, engine.skills.count(), 0);
        Player member = new Player("Member", 102, engine.skills.count(), 0);
        Player loner = new Player("Loner", 103, engine.skills.count(), 0);
        fastrsc.server.model.player.Party party = new fastrsc.server.model.player.Party();
        fastrsc.server.model.player.Party.Member lead = new fastrsc.server.model.player.Party.Member("Leader");
        lead.player = leader;
        lead.rank = fastrsc.server.model.player.Party.LEADER;
        fastrsc.server.model.player.Party.Member other = new fastrsc.server.model.player.Party.Member("Member");
        other.player = member;
        party.leader = lead;
        party.members.add(lead);
        party.members.add(other);
        leader.party = party;
        member.party = party;

        Party view = world.player(leader).getParty();
        assertSame(view, world.player(member).getParty(), "one view per party, as content compares them");
        assertNull(world.player(loner).getParty());
        assertEquals(List.of("Leader", "Member"), view.getPlayers().stream().map(PartyPlayer::getUsername).toList());
        assertEquals(PartyRank.LEADER, view.getPlayer("leader").getRank(), "by name, ignoring case");
        assertSame(world.player(member), view.getPlayer("Member").getPlayerReference());
        assertNull(view.getPlayer("Nobody"));

        Map<Long, Player> online = Map.of(101L, leader, 102L, member, 103L, loner);
        engine.onlinePlayer = online::get;
        GroundItem leaders = new GroundItem(10, 1, false, 101, 0, 120, 648, null);
        GroundItem loners = new GroundItem(10, 1, false, 103, 0, 120, 648, null);
        GroundItem gones = new GroundItem(10, 1, false, 999, 0, 120, 648, null);
        assertFalse(leaders.belongsTo(engine, member));
        view.getPlayer("Leader").setShareLoot(1);
        assertEquals(1, lead.shareLoot, "written through to the engine's member");
        assertTrue(leaders.belongsTo(engine, member), "a member's, in a party of two whose leader shares loot");
        // Only an item of a member online is the party's: a deliberate deviation (design §2, U160).
        assertFalse(loners.belongsTo(engine, member), "the item of a player in no party");
        assertFalse(gones.belongsTo(engine, member), "the item of a player offline");
        assertFalse(leaders.belongsTo(engine, loner));

        List<Object> removed = new ArrayList<>();
        engine.removeFromParty = (p, name) -> removed.add(name);
        view.removePlayer("Member");
        assertEquals(List.of("Member"), removed, "the engine's removal");
    }

    @Test
    void a_cache_save_stores_the_spell_timer_and_writes_the_cache_alone() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        Player p = new Player("Saver", 104, engine.skills.count(), 0);
        p.lastSpellCast = 12_345;
        List<Player> saves = new ArrayList<>();
        List<Player> cacheWrites = new ArrayList<>();
        engine.queueSave = saves::add;
        engine.saveCache = cacheWrites::add;
        world.getServer().playerService(new fastrsc.content.api.service.PlayerService(world));
        world.getServer().getPlayerService().savePlayerCache(world.player(p));
        assertEquals(12_345L, p.cache.get("last_spell_cast"), "PlayerService.java:435");
        assertEquals(List.of(p), cacheWrites, "querySavePlayerCache (PlayerService.java:440)");
        assertEquals(List.of(), saves, "no whole save, which would recount the quest points");
    }

    /**
     * {@code getKillCache} (Player.java:1198-1200) iterates as upstream's {@code HashMap} (:111) filled by the same puts:
     * the bins in index order, and two ids of one bin (19 and 3 of sixteen) in the order they were first put.
     */
    @Test
    void the_kill_cache_is_upstreams_hash_order_for_ids_of_one_bucket() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        Player p = new Player("Killer", 105, engine.skills.count(), 0);
        p.putKills(19, 1);
        p.putKills(11, 1);
        p.putKills(3, 2);
        p.putKills(19, 4);
        assertEquals(List.of(19, 3, 11), new ArrayList<>(world.player(p).getKillCache().keySet()));
        assertEquals(4, world.player(p).getKillCache().get(19));
        Player q = new Player("Slayer", 106, engine.skills.count(), 0);
        q.putKills(3, 2);
        q.putKills(19, 1);
        assertEquals(List.of(3, 19), new ArrayList<>(world.player(q).getKillCache().keySet()));
        // Thirteen keys double the table to 32 bins (HashMap.resize), which parts 19 from 3, puts 35 behind 3 and keeps 11 ahead of 107.
        for (int id = 100; id < 109; id++) {
            p.putKills(id, 1);
        }
        p.putKills(35, 1);
        assertEquals(List.of(3, 35, 100, 101, 102, 103, 104, 105, 106, 11, 107, 108, 19),
                new ArrayList<>(world.player(p).getKillCache().keySet()));
    }

    /**
     * Player.java:1032-1038: a player is every player of its username, so one logged in again is the player an NPC was
     * summoned for (MageArena.java:601, :614, :787, :808; LegendsQuestNezikchened.java:78-83, :212-240). Upstream's has no
     * hashCode (:1040-1045), so a hashed collection keeps telling the two apart by their objects, as
     * LegendsQuestHolyWater's map does (LegendsQuestHolyWater.java:21, :105).
     */
    @Test
    void a_player_is_every_player_of_its_username() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        fastrsc.content.api.model.entity.player.Player before = world.player(new Player("Bob", 101, engine.skills.count(), 0));
        fastrsc.content.api.model.entity.player.Player after = world.player(new Player("Bob", 101, engine.skills.count(), 0));
        fastrsc.content.api.model.entity.player.Player other = world.player(new Player("Carol", 102, engine.skills.count(), 0));
        assertEquals(before, after, "the player logged in again");
        assertFalse(before.equals(other));
        Map<fastrsc.content.api.model.entity.player.Player, String> byPlayer = new java.util.HashMap<>();
        byPlayer.put(before, "the holy water's timer");
        assertNull(byPlayer.get(after), "found by its object, as upstream's map finds it");
    }

    /**
     * Inventory.java:664-676: with the equipment tab, an item worn is held whether or not the item asked for is noted, so
     * a batch's "still have the tool" check passes for the tool wielded mid-batch (CustomInvUseOnItem.java:81).
     */
    @Test
    void a_worn_item_is_held_on_a_world_with_the_equipment_tab() throws IOException {
        int machette = 1172;
        for (boolean tab : new boolean[] {true, false}) {
            GameWorld engine = engine(Map.of("want_equipment_tab", String.valueOf(tab)));
            World world = world(engine);
            Player p = new Player("Slicer", 107, engine.skills.count(), 0);
            p.equipment[4] = new fastrsc.server.model.player.Item(machette, 1, false, true);
            fastrsc.content.api.model.container.Inventory inventory = world.player(p).getCarriedItems().getInventory();
            assertEquals(tab, inventory.hasCatalogID(machette, false), "the machette worn, the tab " + tab);
            assertEquals(tab, inventory.hasCatalogID(machette, true), "the worn search reads the id alone, the tab " + tab);
        }
    }

    /**
     * Upstream's item ids are its server's database's (MySqlGameDatabase.java:41, :2854-2860), one per world: an id names an
     * item of its own world only, and the ids of items gone are not kept.
     */
    @Test
    void an_items_id_is_its_worlds_and_goes_with_the_item() throws IOException {
        GameWorld engine = engine(Map.of());
        World one = world(engine);
        World two = world(engine);
        fastrsc.server.model.player.Item kept = new fastrsc.server.model.player.Item(1, 1, false, false);
        long id = fastrsc.content.api.model.container.Item.of(one, kept).getItemId();
        assertSame(kept, one.itemIds().item(id));
        assertNull(two.itemIds().item(id), "world two holds no item of world one's id");
        for (int i = 0; i < 10_000; i++) {
            fastrsc.content.api.model.container.Item.of(one, new fastrsc.server.model.player.Item(1, 1, false, false)).getItemId();
        }
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (one.itemIds().size() > 1) {
            assertTrue(System.nanoTime() < deadline, "the ids of items collected are still held: " + one.itemIds().size());
            System.gc();
        }
        assertSame(kept, one.itemIds().item(id), "the item still held keeps its id");
    }

    @Test
    void the_world_has_an_npc_while_it_is_in_the_list() throws IOException {
        GameWorld engine = engine(Map.of());
        engine.populate();
        World world = world(engine);
        fastrsc.server.model.Npc first = null;
        for (fastrsc.server.model.Npc n : engine.npcs) {
            if (n != null) {
                first = n;
                break;
            }
        }
        Npc view = world.npc(first);
        assertTrue(world.hasNpc(view));
        engine.unregisterNpc(first);
        assertFalse(world.hasNpc(view));
    }

    @Test
    void harvesting_definitions_come_from_the_world_image() throws IOException {
        World world = world(engine(Map.of()));
        EntityHandler defs = world.getServer().getEntityHandler();
        // ObjectHarvesting.xml: the first bush, 1243.
        ObjectHarvestingDef bush = defs.getObjectHarvestingDef(1243);
        assertEquals(15, bush.getReqLevel());
        assertEquals(855, bush.getProdId());
        assertEquals(40, bush.getExp());
        assertEquals(1, bush.getExhaust());
        assertEquals(30, bush.getRespawnTime());
        assertSame(bush, defs.getObjectHarvestingDef(1243));
        assertNull(defs.getObjectHarvestingDef(1));
    }

    @Test
    void a_username_lookup_reads_the_staff_index_and_the_accounts_former_name() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        int[] max = new int[engine.skills.count()];
        java.util.Arrays.fill(max, 2);
        fastrsc.server.persist.CharacterRow row = new fastrsc.server.persist.CharacterRow(7, "Webby", "x", 10, 120, 648, 1_000, 2_000,
                "0.0.0.0", 0, 0, 0, max.clone(), max, new long[max.length], List.of(), List.of(), List.of(), Map.of(), Map.of(),
                Map.of(), null, null, null, null, List.of(), List.of(), null);
        engine.sql = new fastrsc.server.SqlLane(fastrsc.server.Handoff.waiting(fastrsc.server.NotBuilt.STOPPING), new OneRow(row), engine.events, line -> {});
        world.getServer().sql(engine.sql);
        world.getServer().clock(engine);
        engine.staffIndex = new fastrsc.server.persist.StaffIndex(List.of(new fastrsc.server.persist.StaffIndex.Entry(row.id(), row.username(),
                row.groupId(), 0, row.lastIp(), "0.0.0.0", row.lastLogin(), 2 * max.length, null, null)));
        fastrsc.content.api.database.GameDatabase db = world.getServer().getDatabase();

        engine.account = name -> name.equalsIgnoreCase("Webby") ? new fastrsc.server.social.Backbone.Account("Webby", "Spider", 10) : null;

        assertNull(db.queryLoadPlayerData("nobody"));
        assertNull(db.getProperUsernameCapitalization("nobody"));
        fastrsc.content.api.database.struct.PlayerData offline = db.queryLoadPlayerData("webby");
        assertEquals(7, offline.playerId);
        assertEquals("Webby", offline.username, "the row's capitalisation");
        assertEquals(10, offline.groupId);
        assertEquals(2 * max.length, offline.totalLevel, "the max levels' sum, as the save wrote it");
        assertEquals(2_000, offline.loginDate, "the stamp registerPlayer wrote (World.java:678)");
        assertEquals(0, offline.creationDate, "not read by this query (MySqlGameDatabase.java:617-660)");
        assertEquals("Spider", offline.former_name, "the account's, offline (MySqlGameDatabase.java:620)");
        fastrsc.content.api.database.struct.PlayerFriend proper = db.getProperUsernameCapitalization("WEBBY");
        assertEquals("Webby", proper.playerName);
        assertEquals("Spider", proper.formerName, "MySqlGameDatabase.java:138");

        Player online = new Player("Webby", fastrsc.content.api.util.rsc.DataConversions.usernameToHash("Webby"), engine.skills.count(), 0);
        online.loginStamp = 3_000;
        engine.onlinePlayer = hash -> hash == online.usernameHash ? online : null;
        assertEquals(2_000, db.queryLoadPlayerData("WEBBY").loginDate, "the row, which the join's write made the login's");
        assertEquals(7, db.queryLoadPlayerData("web%").playerId, "a like pattern, as SQLite matches it");
        assertEquals(7, db.playerIdFromUsername("WEBBY"));
        assertEquals(-1, db.playerIdFromUsername("web%"), "escaped: SQLite reads the backslash as a character");
    }

    /**
     * The staff database over the staff index and the store: the mute keys read and written in the index as the
     * store's rows are, the statements only MySQL runs (U110) as MySQL runs them, the offline items removed by the slot
     * the retrieval handed them out from, and each write sent to the store.
     */
    @Test
    void the_staff_database_keeps_its_index_and_writes_the_store() throws IOException {
        GameWorld engine = engine(Map.of());
        World world = world(engine);
        int[] max = new int[engine.skills.count()];
        java.util.Arrays.fill(max, 2);
        fastrsc.server.persist.CharacterRow row = new fastrsc.server.persist.CharacterRow(7, "Webby", "x", 10, 120, 648, 1_000, 2_000,
                "1.2.3.4", 0, 0, 0, max.clone(), max, new long[max.length],
                List.of(new fastrsc.server.persist.CharacterRow.Slot(0, 10, 100, false, false),
                        new fastrsc.server.persist.CharacterRow.Slot(1, 20, 1, false, false)),
                List.of(), List.of(new fastrsc.server.persist.CharacterRow.Slot(0, 10, 5, false, false),
                        new fastrsc.server.persist.CharacterRow.Slot(1, 546, 1, false, false)),
                Map.of(), Map.of(), Map.of(), null, null, null, null, List.of(), List.of(), null);
        StaffStore store = new StaffStore(new OneRow(row));
        engine.sql = new fastrsc.server.SqlLane(fastrsc.server.Handoff.waiting(fastrsc.server.NotBuilt.STOPPING), store, engine.events, line -> {});
        world.getServer().sql(engine.sql);
        world.getServer().clock(engine);
        world.getServer().playerService(new fastrsc.content.api.service.PlayerService(world));
        fastrsc.server.persist.StaffIndex.CacheValue five = new fastrsc.server.persist.StaffIndex.CacheValue(3, "500");
        engine.staffIndex = new fastrsc.server.persist.StaffIndex(List.of(
                new fastrsc.server.persist.StaffIndex.Entry(7, "Webby", 10, 0, "1.2.3.4", "1.2.3.4", 2_000, 2, five, null),
                new fastrsc.server.persist.StaffIndex.Entry(8, "Other", 10, 0, "1.2.3.4", "1.2.3.4", 2_000, 2, null, null),
                new fastrsc.server.persist.StaffIndex.Entry(9, "Far", 10, 0, "5.6.7.8", "5.6.7.8", 2_000, 2,
                        new fastrsc.server.persist.StaffIndex.CacheValue(3, "9"), null)));
        fastrsc.content.api.database.GameDatabase db = world.getServer().getDatabase();

        assertEquals("Player(s) unmuted successfully", db.unmutePlayersByLoginIp("1.2.3.4"));
        assertEquals(0, db.checkPlayerMute(7, 0));
        assertEquals(Integer.MIN_VALUE, db.checkPlayerMute(8, 0), "no key, none made");
        assertEquals(9, db.checkPlayerMute(9, 0), "another IP's");
        db.queryBatchInsertPlayerMutes(List.of("other", "nobody"), 1234, 1);
        assertEquals(Map.of("other", 1234L), db.queryCheckPlayerMutesByUsernames(List.of("OTHER", "webby"), 1));
        db.batchUpdatePlayerMutes(List.of("webby", "other"), 99, 1);
        assertEquals(Map.of("other", 99L), db.queryCheckPlayerMutesByUsernames(List.of("other", "webby"), 1), "an update makes no key");
        db.insertPlayerMute(9, -1, 0);
        assertEquals(-1, db.checkPlayerMute(9, 0));

        List<fastrsc.content.api.model.container.Item> inventory = world.getServer().getPlayerService().retrievePlayerInventory("webby");
        assertEquals(List.of(10, 20), inventory.stream().map(fastrsc.content.api.model.container.Item::getCatalogId).toList());
        db.inventoryRemove(8, inventory.get(0));
        db.inventoryRemove(7, inventory.get(1));
        List<fastrsc.content.api.model.container.Item> bank = world.getServer().getPlayerService().retrievePlayerBank("webby");
        org.junit.jupiter.api.Assertions.assertThrows(fastrsc.content.api.database.GameDatabaseException.class,
                () -> db.bankRemovePartialStack(7, bank.get(1), 1), "StackIsZero");
        db.bankRemovePartialStack(7, bank.get(0), 2);
        db.itemPurge(bank.get(1));
        org.junit.jupiter.api.Assertions.assertThrows(fastrsc.content.api.database.GameDatabaseException.class,
                () -> world.getServer().getPlayerService().retrievePlayerBank("nobody"));
        assertEquals(List.of("clearMutesByLoginIp 1.2.3.4", "insertCache [8] global_mute 3 1234", "updateCache [8] global_mute 99",
                "insertCache [9] mute_expires 3 -1", "removeItem 7 0 1", "setItemAmount 7 2 0 3", "removeItem 7 2 1"), store.calls);
    }

    /** {@link OneRow}'s character, recording each staff write. */
    private static final class StaffStore implements fastrsc.server.persist.CharacterStore {
        private final OneRow rows;
        final List<String> calls = new java.util.ArrayList<>();

        StaffStore(OneRow rows) {
            this.rows = rows;
        }

        private java.util.concurrent.CompletableFuture<Void> call(String what) {
            calls.add(what);
            return java.util.concurrent.CompletableFuture.completedFuture(null);
        }

        @Override
        public java.util.concurrent.CompletableFuture<java.util.Optional<fastrsc.server.persist.CharacterRow>> load(String username) {
            return rows.load(username);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> insertCache(String username, List<Long> ids, String key, int type, String value) {
            return call("insertCache " + ids + " " + key + " " + type + " " + value);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> updateCache(String username, List<Long> ids, String key, String value) {
            return call("updateCache " + ids + " " + key + " " + value);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> clearMutesByLoginIp(String ip) {
            return call("clearMutesByLoginIp " + ip);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> removeItem(String username, long characterId, int container,
                fastrsc.server.persist.CharacterRow.Slot loaded) {
            return call("removeItem " + characterId + " " + container + " " + loaded.slot());
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> setItemAmount(String username, long characterId, int container,
                fastrsc.server.persist.CharacterRow.Slot loaded, int amount) {
            return call("setItemAmount " + characterId + " " + container + " " + loaded.slot() + " " + amount);
        }

        @Override
        public java.util.concurrent.CompletableFuture<fastrsc.server.persist.CharacterRow> create(fastrsc.server.persist.NewCharacter c) {
            return rows.create(c);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            return rows.registeredSince(ip, sinceSec);
        }

        @Override
        public java.util.concurrent.CompletableFuture<List<String>> usernames() {
            return rows.usernames();
        }

        @Override
        public java.util.concurrent.CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            return rows.accounts();
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> save(fastrsc.server.persist.CharacterRow r) {
            return rows.save(r);
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            return rows.saveMaxSkill(id, skill, max);
        }

        @Override
        public void close() {}
    }

    /** A store holding one character, found by name ignoring case. */
    private record OneRow(fastrsc.server.persist.CharacterRow row) implements fastrsc.server.persist.CharacterStore {
        @Override
        public java.util.concurrent.CompletableFuture<java.util.Optional<fastrsc.server.persist.CharacterRow>> load(String username) {
            return java.util.concurrent.CompletableFuture.completedFuture(
                    row.username().equalsIgnoreCase(username) ? java.util.Optional.of(row) : java.util.Optional.empty());
        }

        @Override
        public java.util.concurrent.CompletableFuture<fastrsc.server.persist.CharacterRow> create(fastrsc.server.persist.NewCharacter c) {
            throw new UnsupportedOperationException();
        }

        @Override
        public java.util.concurrent.CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            throw new UnsupportedOperationException();
        }

        @Override
        public java.util.concurrent.CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        @Override
        public java.util.concurrent.CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> save(fastrsc.server.persist.CharacterRow r) {
            throw new UnsupportedOperationException();
        }

        @Override
        public java.util.concurrent.CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void close() {}
    }

    private static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return Path.of(root);
    }

    /** Uranium's world, {@code overrides} over its conf. */
    private static GameWorld engine(Map<String, String> overrides) throws IOException {
        Path dataRoot = dataRoot();
        String conf = "uranium.conf";
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf)).override(overrides);
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        Settings settings = Settings.read(raw, config.game().gameTick(), true);
        return new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
    }

    /** The content API's world over {@code engine}, as {@code ContentModule} makes it, with only what this test reaches. */
    private static World world(GameWorld engine) throws IOException {
        Path dataRoot = dataRoot();
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve("uranium.conf"));
        Settings settings = Settings.read(raw, engine.config.game().gameTick(), true);
        fastrsc.content.api.constants.Skill.init(engine.skills.names());
        ServerConfiguration config = new ServerConfiguration(engine.config, settings);
        Server server = new Server(config, new EntityHandler(engine.image.definitions()),
                new fastrsc.content.api.event.rsc.handler.GameEventHandler(engine.events),
                new fastrsc.content.api.util.languages.I18NService(dataRoot),
                new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(engine.skills)));
        Content.Engine handlers = new Content.Engine(engine, settings, null, null, null, null, i -> null, List::of, List.of(), Map.of(),
                dataRoot, null, null, null, null, null);
        return new World(server, handlers);
    }
}
