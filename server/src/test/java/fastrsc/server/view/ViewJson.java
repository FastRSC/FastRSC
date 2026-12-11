package fastrsc.server.view;

import fastrsc.server.feed.TapWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Shops;
import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A player's {@link PlayerView} as the owner streams' golden files hold it (docs/2026-11-24-world-map.md §7.5): itself,
 * its players and NPCs in list order, a player's name where its look was sent, and the ground items, scenery and
 * boundaries it holds, those sorted, each as the client was sent it (ids past the family's limits left out, a scenery's
 * direction for the custom client alone). Tiles are absolute. A deliberate deviation (design §2, D-map-link).
 */
public final class ViewJson {

    private ViewJson() {}

    public static Map<String, Object> of(Player p) {
        PlayerView v = p.view;
        ClientProfile profile = p.profile;
        Codecs.StreamLayout l = Codecs.streamLayout(profile.family());
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("self", List.of(p.index, p.x, p.y, p.sprite));
        List<Object> players = new ArrayList<>();
        for (int i = 0; i < v.players.size(); i++) {
            Player o = v.players.get(i);
            if (o != null) {
                Map<String, Object> e = new LinkedHashMap<>();
                e.put("at", List.of(v.players.indexAt(i), o.x, o.y, o.sprite));
                e.put("name", v.players.knownAt(i) != LocalPlayers.UNKNOWN ? o.username : null);
                players.add(e);
            }
        }
        out.put("players", players);
        List<Object> npcs = new ArrayList<>();
        for (int i = 0; i < v.npcs.size(); i++) {
            Npc n = v.npcs.get(i);
            if (n != null) {
                npcs.add(List.of(profile.npcIndex(v.npcs.indexAt(i)), n.x, n.y, n.sprite, n.id));
            }
        }
        out.put("npcs", npcs);
        List<List<Integer>> items = new ArrayList<>();
        for (int i = 0; i < v.items.size(); i++) {
            GroundItem g = v.items.get(i);
            if (g != null && within(l.maxItem(), g.id)) {
                items.add(List.of(g.x, g.y, g.id));
            }
        }
        out.put("items", sorted(items));
        boolean custom = l.view() == Codecs.VIEW_CUSTOM;
        List<List<Integer>> scenery = new ArrayList<>();
        for (int i = 0; i < v.objects.size(); i++) {
            WorldObject w = v.objects.get(i);
            int id = w == null ? 0 : ViewUpdater.retroRock(p, w);
            if (w != null && within(l.maxScenery(), id)) {
                scenery.add(custom ? List.of(w.x(), w.y(), id, w.direction()) : List.of(w.x(), w.y(), id));
            }
        }
        out.put("scenery", sorted(scenery));
        List<List<Integer>> walls = new ArrayList<>();
        for (int i = 0; i < v.walls.size(); i++) {
            WorldObject w = v.walls.get(i);
            if (w != null && within(l.maxBoundary(), w.id())) {
                walls.add(List.of(w.x(), w.y(), w.id(), w.direction()));
            }
        }
        out.put("boundaries", sorted(walls));
        return out;
    }

    private static boolean within(int max, int id) {
        return max < 0 || id <= max;
    }

    /** Whether {@code p}'s client is sent the packet the custom client's generator numbers {@code custom}. */
    public static boolean sent(GameWorld world, Player p, int custom) {
        return Codecs.generator(p.profile.family(), world).opcode(new Outbound.Built(custom, new byte[0])) >= 0;
    }

    /**
     * What {@code p}'s client holds for its panels and screens, as the server holds it and the family is sent it, for the
     * page's client state (web/frontend/src/world/own/client.ts): the inventory (each id as shown, the amount where it is
     * sent, else 1, the worn and noted flags), the equipment tab's slots, the equipment stats, the stats (38's nineteen in
     * its order, 69's and 115's sixteen, no experience for 38 and 69), quest points, quests (the custom client's list, an
     * authentic client's fifty completed flags), prayers, fatigue in 750ths, combat style, game and privacy settings,
     * friends (name, online) and ignores by name, the bank and the shop (whether open, and while open what they show),
     * the bank presets (as the server holds them, which it sends only at login),
     * the trade and the duel (their stage, the other player, the offers as sent, the accepts as told), the option menu
     * and the sleep screen, the kill counts, the tutorial and black hole flags as last sent, whether in a party. {@code tracked} is what only the packets carry, which the test keeps: messages,
     * private messages, the last box, deaths, logout, the wrong sleep word. A family's field it is never sent is null, or an
     * empty list.
     */
    public static Map<String, Object> client(TapWorld w, Player p, Map<String, Object> tracked) {
        GameWorld world = w.world;
        ClientProfile.Family f = p.profile.family();
        boolean custom = f == ClientProfile.Family.CUSTOM;
        boolean r235 = f == ClientProfile.Family.R235;
        boolean r115 = f == ClientProfile.Family.R115;
        boolean r38 = f == ClientProfile.Family.R38;
        boolean retro = r38 || f == ClientProfile.Family.R69;
        boolean notes = custom && world.config.bank().wantBankNotes();
        Map<String, Object> out = new LinkedHashMap<>();

        List<Object> inventory = new ArrayList<>();
        for (Item i : p.inventory) {
            boolean amounted = def(world, i.id).isStackable() || i.noted;
            int amount = retro || r115 ? i.amount & 0xFFFF : i.amount;
            inventory.add(List.of(WorldEntry.safeItemId(world, p, i.id, i.noted), amounted ? amount : 1, i.wielded ? 1 : 0,
                    custom && i.noted ? 1 : 0));
        }
        out.put("inventory", inventory);
        List<List<Integer>> equipment = new ArrayList<>();
        if (sent(world, p, 254) && world.config.custom().wantEquipmentTab()) {
            for (Item i : p.equipment) {
                if (i != null) {
                    ItemDef d = def(world, i.id);
                    equipment.add(List.of(d.wornItemIndex(), i.id, d.isStackable() ? i.amount : 1));
                }
            }
        }
        out.put("equipment", sorted(equipment));
        Outbound.EquipmentStats e = w.entry.equipmentStats(p);
        out.put("equipmentStats", List.of(e.armour(), e.aim(), e.power(), e.magic(), e.prayer()));

        Outbound.Stats s = w.entry.stats(p);
        Map<String, Object> stats = new LinkedHashMap<>();
        if (r38) {
            stats.put("current", retroStats(s, true));
            stats.put("base", retroStats(s, false));
            stats.put("xp", null);
        } else {
            int n = custom ? s.current().length : r115 || retro ? 16 : 18;
            List<Integer> current = new ArrayList<>();
            List<Integer> base = new ArrayList<>();
            List<Long> xp = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                current.add(retro ? s.current()[i] : s.shownCurrent(i));
                base.add(retro ? s.max()[i] : s.shownMax(i));
                xp.add(Integer.toUnsignedLong(custom ? Xp.customWire(s.xp()[i]) : Xp.authenticWire(s.xp()[i])));
            }
            stats.put("current", current);
            stats.put("base", base);
            stats.put("xp", retro ? null : xp);
        }
        out.put("stats", stats);
        out.put("questPoints", r38 ? null : s.questPoints());

        List<Object> quests = null;
        if (sent(world, p, 5)) {
            quests = new ArrayList<>();
            Outbound.Quests q = w.entry.quests(p);
            if (custom) {
                for (int i = 0; i < q.ids().length; i++) {
                    quests.add(List.of(q.ids()[i], q.stages()[i], q.names()[i], q.stages()[i] < 0 ? 1 : 0));
                }
            } else {
                int[] complete = new int[Math.max(50, q.ids().length)];
                for (int i = 0; i < q.ids().length; i++) {
                    complete[q.ids()[i]] = q.stages()[i] < 0 ? 1 : 0;
                }
                for (int i = 0; i < 50; i++) {
                    quests.add(Arrays.asList(i, null, null, complete[i]));
                }
            }
        }
        out.put("quests", quests);
        List<Integer> prayers = null;
        if (sent(world, p, 206)) {
            prayers = new ArrayList<>();
            for (boolean b : p.prayers) {
                prayers.add(b ? 1 : 0);
            }
        }
        out.put("prayers", prayers);
        out.put("fatigue", sent(world, p, 114) ? p.fatigue / 200 : null);
        out.put("combatStyle", sent(world, p, 129) ? p.combatStyle : null);
        Outbound.GameSettings g = w.entry.gameSettings(p);
        out.put("settings", Arrays.asList(g.camera(), g.mouse(), retro || r115 ? null : g.sound()));
        int[] v = p.privacy;
        out.put("privacy", custom ? Arrays.asList(v[0], v[1], v[2], v[3], null)
                : retro ? Arrays.asList(on(v[0]), on(v[1]), on(v[2]), null, on(v[4]))
                : Arrays.asList(on(v[0]), on(v[1]), on(v[2]), on(v[3]), null));

        boolean names = custom || r235;
        List<List<Object>> friends = new ArrayList<>();
        for (Outbound.FriendUpdate u : w.friends.friendList(p).friends()) {
            friends.add(List.of(names ? u.name() : shownName(u.name()), (u.onlineStatus() & 6) != 0 ? 1 : 0));
        }
        friends.sort(Comparator.comparing(r -> ((String) r.get(0)).toLowerCase(java.util.Locale.ROOT)));
        out.put("friends", friends);
        List<String> ignores = new ArrayList<>();
        for (String name : w.friends.ignoreList(p).names()) {
            ignores.add(names ? name : shownName(name));
        }
        ignores.sort(Comparator.comparing(n -> n.toLowerCase(java.util.Locale.ROOT)));
        out.put("ignores", ignores);

        Map<String, Object> bank = new LinkedHashMap<>();
        boolean bankOpen = p.accessingBank && sent(world, p, 42);
        bank.put("open", bankOpen);
        if (bankOpen) {
            int max = fastrsc.server.player.Items.maxBankSize(world.config);
            bank.put("max", custom ? Integer.valueOf(max) : r115 ? null : Integer.valueOf(Math.min(max, 255)));
            List<List<Integer>> items = new ArrayList<>();
            for (Item i : p.bank) {
                items.add(List.of(WorldEntry.safeItemId(world, p, i.id, i.noted), i.amount));
            }
            bank.put("items", items);
        }
        out.put("bank", bank);
        out.put("presets", sent(world, p, 150) && world.config.custom().wantBankPresets() ? presets(world, p) : null);

        Map<String, Object> shop = new LinkedHashMap<>();
        boolean shopOpen = p.shop != null && sent(world, p, 101);
        shop.put("open", shopOpen);
        if (shopOpen) {
            Outbound.ShopOpen o = Shops.shopOpen(world, p, p.shop);
            boolean whole = custom || r235;
            shop.put("general", o.general());
            shop.put("sell", o.sellModifier());
            shop.put("buy", o.buyModifier());
            shop.put("sensitivity", whole ? o.stockSensitivity() : null);
            List<List<Integer>> items = new ArrayList<>();
            for (int i = 0; i < o.ids().length; i++) {
                int a = o.amounts()[i];
                items.add(List.of(o.ids()[i], a, whole ? o.baseAmounts()[i] : a + Math.max(-127, Math.min(o.baseAmounts()[i] - a, 127))));
            }
            shop.put("items", items);
        }
        out.put("shop", shop);

        // The confirm screen is a screen of its own: neither side has accepted it as far as the client was told.
        Player with = p.trade.recipient;
        Map<String, Object> trade = null;
        if (p.trade.active && with != null && sent(world, p, 92)) {
            boolean confirm = p.trade.accepted && with.trade.accepted && sent(world, p, 20);
            trade = new LinkedHashMap<>();
            trade.put("stage", confirm ? "confirm" : "offer");
            trade.put("with", with.index);
            trade.put("withName", confirm ? names ? with.username : shownName(with.username) : null);
            trade.put("theirs", confirm ? offer(world, null, with.trade.offer, notes) : offer(world, p, with.trade.offer, retro ? 0xFFFF : -1, notes));
            trade.put("mine", confirm || custom ? offer(world, null, p.trade.offer, notes) : null);
            trade.put("accepted", !confirm && p.trade.accepted);
            trade.put("otherAccepted", !confirm && sent(world, p, 162) && with.trade.accepted);
        }
        out.put("trade", trade);
        with = p.duel.recipient;
        Map<String, Object> duel = null;
        if (p.duel.active && with != null && !p.duel.dueling() && sent(world, p, 176)) {
            boolean confirm = p.duel.accepted && with.duel.accepted && sent(world, p, 172);
            duel = new LinkedHashMap<>();
            duel.put("stage", confirm ? "confirm" : "offer");
            duel.put("with", with.index);
            duel.put("withName", confirm ? names ? with.username : shownName(with.username) : null);
            duel.put("theirs", confirm ? offer(world, null, with.duel.offer, notes) : offer(world, p, with.duel.offer, -1, notes));
            duel.put("mine", confirm ? offer(world, null, p.duel.offer, notes) : null);
            List<Integer> rules = new ArrayList<>();
            for (boolean b : p.duel.options) {
                rules.add(b ? 1 : 0);
            }
            duel.put("rules", rules);
            duel.put("accepted", !confirm && p.duel.accepted);
            duel.put("otherAccepted", !confirm && sent(world, p, 253) && with.duel.accepted);
        }
        out.put("duel", duel);

        List<String> menu = null;
        if (p.menuHandler != null && sent(world, p, 245)) {
            menu = new ArrayList<>(List.of(p.menuHandler.getOptions()));
            if (!custom && menu.size() > 5) {
                menu = menu.subList(0, 5);
            }
        }
        out.put("menu", menu);
        out.put("kills", sent(world, p, 147) ? List.of(p.npcKills, p.lastNpcKilledId, p.kills.getOrDefault(p.lastNpcKilledId, 0)) : null);
        out.put("tutorial", sent(world, p, 111) && p.out.toldOnTutorial);
        out.put("blackHole", sent(world, p, 115) && p.out.toldOnBlackHole);
        out.put("party", sent(world, p, 116) && p.party != null);
        Map<String, Object> sleep = new LinkedHashMap<>();
        boolean asleep = p.sleeping && sent(world, p, 117);
        sleep.put("open", asleep);
        // A client not sent the sleep screen's fatigue shows the fatigue it held when the screen opened.
        sleep.put("fatigue", asleep ? (sent(world, p, 244) ? p.sleepStateFatigue : p.fatigue) / 200 : null);
        sleep.put("wrongWord", tracked.get("wrongWord"));
        out.put("sleep", sleep);
        for (Map.Entry<String, Object> t : tracked.entrySet()) {
            if (!t.getKey().equals("wrongWord")) {
                out.put(t.getKey(), t.getValue() instanceof List<?> l ? new ArrayList<>(l) : t.getValue());
            }
        }
        return out;
    }

    /**
     * The bank presets as the custom client holds them from packet 150 (PacketHandler.java:2896-2950): each preset's
     * inventory slots (slot, id, amount, noted) and equipment slots (slot, id, amount), the amount 1 where it is not sent;
     * the server's fourteen equipment slots folded into the client's eleven, 5 to 7 onto 0 to 2 and the rest past 7 down
     * three, a later slot over an earlier.
     */
    private static List<Object> presets(GameWorld world, Player p) {
        List<Object> out = new ArrayList<>();
        for (int s = 0; s < Player.BANK_PRESETS; s++) {
            List<List<Integer>> inventory = new ArrayList<>();
            Item[] inv = p.presetInventory[s];
            for (int k = 0; k < inv.length; k++) {
                Item i = inv[k];
                if (i != null && i.id != -1) {
                    inventory.add(List.of(k, i.id, def(world, i.id).isStackable() || i.noted ? i.amount : 1, i.noted ? 1 : 0));
                }
            }
            Map<Integer, List<Integer>> worn = new TreeMap<>();
            Item[] eq = p.presetEquipment[s];
            for (int k = 0; k < eq.length; k++) {
                Item i = eq[k];
                if (i != null && i.id != -1) {
                    int slot = k >= 5 && k <= 7 ? k - 5 : k > 7 ? k - 3 : k;
                    worn.put(slot, List.of(slot, i.id, def(world, i.id).isStackable() ? i.amount : 1));
                }
            }
            Map<String, Object> preset = new LinkedHashMap<>();
            preset.put("inventory", inventory);
            preset.put("equipment", new ArrayList<>(worn.values()));
            out.add(preset);
        }
        return out;
    }

    private static ItemDef def(GameWorld world, int id) {
        return world.image.definitions().item(id);
    }

    private static int on(int setting) {
        return setting != 0 ? 1 : 0;
    }

    /** A name as an authentic client shows the hash it is sent ({@code DataConversions.hashToUsername}). */
    private static String shownName(String name) {
        return Logins.hashToUsername(Logins.usernameToHash(name));
    }

    /** An offer as the trade or duel window is sent it: each id as {@code viewer} is shown it, the amount {@code mask}ed. */
    private static List<List<Integer>> offer(GameWorld world, Player viewer, List<Item> offer, int mask, boolean notes) {
        List<List<Integer>> out = new ArrayList<>();
        for (Item i : offer) {
            int id = viewer == null ? i.id : WorldEntry.safeItemId(world, viewer, i.id, i.noted);
            out.add(List.of(id, mask < 0 ? i.amount : i.amount & mask, notes && i.noted ? 1 : 0));
        }
        return out;
    }

    /** An offer as a confirm screen is sent it: each id as it is. */
    private static List<List<Integer>> offer(GameWorld world, Player viewer, List<Item> offer, boolean notes) {
        return offer(world, viewer, offer, -1, notes);
    }

    /**
     * 38's nineteen skills in its order (rev38.Generator): attack, defense, strength, hits, ranged, thieving, influence
     * (the quest points'), the good and evil prayers, the good and evil magics, cooking, tailoring (1), woodcutting,
     * firemaking, crafting, smithing, mining, herblaw.
     */
    private static List<Integer> retroStats(Outbound.Stats s, boolean current) {
        int[] l = current ? s.current() : s.max();
        int prayer = current ? s.shownCurrentPrayer() : s.shownMaxPrayer();
        int magic = current ? s.shownCurrentMagic() : s.shownMaxMagic();
        return List.of(l[0], l[1], l[2], l[3], l[4], l[17], s.influence(), prayer, prayer, magic, magic, l[7], 1, l[8], l[11], l[12],
                l[13], l[14], l[15]);
    }

    private static List<List<Integer>> sorted(List<List<Integer>> rows) {
        Comparator<List<Integer>> c = (a, b) -> {
            for (int i = 0; i < Math.min(a.size(), b.size()); i++) {
                int d = Integer.compare(a.get(i), b.get(i));
                if (d != 0) {
                    return d;
                }
            }
            return Integer.compare(a.size(), b.size());
        };
        rows.sort(c);
        return rows;
    }
}
