package fastrsc.tools.realmbake;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import openrsc.bot.api.container.Inventory;
import openrsc.bot.api.container.InventorySlot;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.defs.ItemDef;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.Transport;
import openrsc.nav.eligibility.EligibilityInputs.Fact;
import openrsc.nav.transports.Banks;
import openrsc.nav.transports.DeclarativeTransport;
import openrsc.nav.transports.EngageSpec;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * {@code api/nav/crossings.json}: what the page's walk needs to take a crossing, or to make a bank stop, that nav-web's
 * {@code serverTransports} does not say, as the session proxy's map walk reads it from nav's own objects
 * (rsc-map-renderer session-proxy-core MapWalk.java, Crossing.java and BankVisit.java, nav TransportClick.java):
 *
 * <ul>
 *   <li>{@code crossings}: by transport name, each crossing the proxy can take ({@link #takes}) that opens a
 *       conversation, talks to NPCs by id, uses the best cutter carried, or refuses notes: {@code awaits} and
 *       {@code dialog} (its menus' keyword groups) and {@code sequenced} ({@link EngageSpec}), {@code npcIds} ({@link
 *       EngageSpec.Target.Npcs}), {@code cutter} ({@link EngageSpec.ItemSelector.BestCutter}), and {@code
 *       refusesNotes}, the kinds of its gate's facts that refuse an item's notes as well as the item
 *       ({@link Fact#refusesNotes}), which the page's planner, told nothing of the pack's notes, cannot weigh;
 *   <li>{@code noteBans}: by each such kind, the items whose notes it refuses;
 *   <li>{@code knife} and {@code meleeWeapons}: the items the best cutter picks from, the knife first;
 *   <li>{@code banks}: each bank stop the planner plans ({@link Banks#on}), by its tile, with what opens it
 *       ({@link Location}): its chest, {@code ::b} alone, or its staff by spawn index and NPC id.
 * </ul>
 */
public final class Crossings {

    private static final ObjectMapper JSON = JsonMapper.builder().build();

    record Crossing(
            boolean awaits,
            List<String[]> dialog,
            boolean sequenced,
            int[] npcIds,
            boolean cutter,
            List<String> refusesNotes) {}

    record Staff(int index, int id) {}

    record Bank(int x, int z, int[] chest, boolean quick, List<Staff> staff) {}

    record File(
            Map<String, Crossing> crossings,
            int knife,
            List<Integer> meleeWeapons,
            List<Bank> banks,
            Map<String, int[]> noteBans) {}

    private Crossings() {}

    /** The file for {@code data}'s world, whose transports are {@code transports}. */
    public static byte[] json(ServerData data, List<Transport> transports) {
        return JSON.writerWithDefaultPrettyPrinter().writeValueAsBytes(of(data, transports));
    }

    static File of(ServerData data, List<Transport> transports) {
        Map<String, Crossing> crossings = new TreeMap<>();
        Map<String, int[]> noteBans = new TreeMap<>();
        for (Transport t : transports) {
            if (!takes(t)) {
                continue;
            }
            EngageSpec spec = ((DeclarativeTransport) t).engageSpec();
            int[] npcIds = spec.target() instanceof EngageSpec.Target.Npcs n ? n.npcIds() : new int[0];
            boolean cutter = switch (spec.action()) {
                case EngageSpec.Action.UseItem u -> u.selector() instanceof EngageSpec.ItemSelector.BestCutter;
                case EngageSpec.Action.ItemCommand c -> c.selector() instanceof EngageSpec.ItemSelector.BestCutter;
                default -> false;
            };
            List<String> refusesNotes = new ArrayList<>();
            for (Fact f : t.prereq().facts()) {
                if (f.refusesNotes()) {
                    String kind = f.kind().name();
                    refusesNotes.add(kind);
                    noteBans.computeIfAbsent(kind, k -> notesRefused(f, data));
                }
            }
            if (spec.awaitsDialog()
                    || !spec.dialog().isEmpty()
                    || npcIds.length > 0
                    || cutter
                    || !refusesNotes.isEmpty()) {
                crossings.put(
                        t.name(),
                        new Crossing(
                                spec.awaitsDialog(),
                                spec.dialog(),
                                spec.sequencedDialog(),
                                npcIds,
                                cutter,
                                refusesNotes));
            }
        }
        List<Integer> melee = new ArrayList<>();
        for (int id = 0; id < data.itemDefs().size(); id++) {
            ItemDef def = data.item(id);
            if (def != null && def.isMeleeWeapon()) {
                melee.add(id);
            }
        }
        List<Bank> banks = new ArrayList<>();
        for (Point tile : Banks.tiles(data)) {
            Location bank = Location.bankAt(tile.x(), tile.y());
            if (bank == null) {
                continue;
            }
            Point chest = bank.chest();
            List<Staff> staff = new ArrayList<>();
            for (int index : bank.npcIndexes()) {
                ServerData.NpcSpawn spawn = data.npcSpawnByServerIndex(index);
                if (spawn != null) {
                    staff.add(new Staff(index, spawn.id()));
                }
            }
            banks.add(new Bank(
                    tile.x(),
                    tile.y(),
                    chest == null ? null : new int[] {chest.x(), chest.y()},
                    bank.quickBankOnly(),
                    staff));
        }
        return new File(crossings, ItemId.KNIFE.id(), melee, banks, noteBans);
    }

    /**
     * The items whose notes {@code f} refuses: each one a pack of its notes alone fails the fact for, as the planner's
     * stop banks them (nav Engine.refusedBy, EligibilityInputs.Fact.refused).
     */
    private static int[] notesRefused(Fact f, ServerData data) {
        List<Integer> out = new ArrayList<>();
        for (int id = 0; id < data.itemDefs().size(); id++) {
            if (ItemId.getById(id) == null) {
                continue;
            }
            Inventory notes = Inventory.of(List.of(new InventorySlot(0, id, 1, false, true)));
            if (f.refused(notes, data).containsKey(id)) {
                out.add(id);
            }
        }
        return out.stream().mapToInt(Integer::intValue).toArray();
    }

    /**
     * Whether the proxy's walk takes {@code t}: one declared as data, with no script of its own (session-proxy-core
     * ProxyRouting.takes), which is every crossing nav-web's {@code serverTransports} lists.
     */
    static boolean takes(Transport t) {
        return t instanceof DeclarativeTransport d && !(d.engageSpec().action() instanceof EngageSpec.Action.Bespoke);
    }
}
