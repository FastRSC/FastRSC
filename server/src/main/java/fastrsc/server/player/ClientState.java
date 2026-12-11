package fastrsc.server.player;

import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

/**
 * What a player's client holds for its panels and screens, as the packets that told it: the login's (WorldEntry.send's
 * order: privacy, game settings, quests, the tutorial and black hole flags as last sent, inventory, stats, equipment
 * stats, the equipment tab's slots, prayers, fatigue, the kill counts as the last kill's packet left them, combat style,
 * the bank presets where the realm has them, friends, ignores, the party where the player is in one), then those of each
 * screen open now: the
 * bank, the shop, the trade and the duel with their offers and accepts, at the confirm screen its packet after them, the
 * option menu, the sleep screen. A map link's seed carries them (docs/2026-11-24-world-map.md §7.5). It reads the player
 * and changes nothing, nor sends anything. A deliberate deviation (design §2, D-map-link).
 */
public final class ClientState implements Function<Player, List<Outbound>> {

    /** {@code SEND_SLEEPSCREEN}'s opcode: the screen, its word's image left out. */
    private static final int SLEEP_SCREEN = 117;

    private final GameWorld world;
    private final WorldEntry entry;
    private final Friends friends;
    private final boolean notes;

    public ClientState(GameWorld world, WorldEntry entry, Friends friends) {
        this.world = world;
        this.entry = entry;
        this.friends = friends;
        this.notes = world.config.bank().wantBankNotes();
    }

    @Override
    public List<Outbound> apply(Player p) {
        List<Outbound> out = new ArrayList<>();
        out.add(entry.privacySettings(p));
        out.add(entry.gameSettings(p));
        out.add(entry.quests(p));
        out.add(new Outbound.OnTutorial(p.out.toldOnTutorial));
        out.add(new Outbound.OnBlackHole(p.out.toldOnBlackHole));
        out.add(entry.inventory(p));
        out.add(entry.stats(p));
        out.add(entry.equipmentStats(p));
        if (world.config.custom().wantEquipmentTab()) {
            out.add(entry.equipment(p));
        }
        out.add(new Outbound.PrayersActive(p.prayers.clone()));
        out.add(new Outbound.Fatigue(p.fatigue));
        out.add(new Outbound.NpcKills(p.npcKills, p.lastNpcKilledId, p.kills.getOrDefault(p.lastNpcKilledId, 0)));
        out.add(new Outbound.CombatStyle(p.combatStyle));
        if (world.config.custom().wantBankPresets()) {
            for (int i = 0; i < Player.BANK_PRESETS; i++) {
                out.add(entry.bankPreset(p, i));
            }
        }
        out.add(friends.friendList(p));
        out.add(friends.ignoreList(p));
        if (p.party != null) {
            out.add(Parties.partyInfo(world, p));
        }
        if (p.accessingBank) {
            out.add(Items.bankOpen(world, p, p.bank));
        }
        if (p.shop != null) {
            out.add(Shops.shopOpen(world, p, p.shop));
        }
        Player with = p.trade.recipient;
        if (p.trade.active && with != null) {
            out.add(new Outbound.TradeWindow(with.index));
            out.add(new Outbound.TradeItems(offered(p, with.trade.offer), shown(p.trade.offer), notes));
            out.add(new Outbound.TradeAccept(false, p.trade.accepted));
            out.add(new Outbound.TradeAccept(true, with.trade.accepted));
            if (p.trade.accepted && with.trade.accepted) {
                out.add(new Outbound.TradeConfirm(with.username, shown(with.trade.offer), notes, shown(p.trade.offer), notes));
            }
        }
        with = p.duel.recipient;
        if (p.duel.active && with != null && !p.duel.dueling()) {
            out.add(new Outbound.DuelWindow(with.index));
            out.add(new Outbound.DuelOpponentItems(offered(p, with.duel.offer), notes));
            out.add(new Outbound.DuelSettings(p.duel.options.clone()));
            out.add(new Outbound.DuelAccept(false, p.duel.accepted));
            out.add(new Outbound.DuelAccept(true, with.duel.accepted));
            if (p.duel.accepted && with.duel.accepted) {
                out.add(new Outbound.DuelConfirm(with.username, shown(with.duel.offer), shown(p.duel.offer), notes, p.duel.options.clone()));
            }
        }
        if (p.menuHandler != null) {
            out.add(new Outbound.Menu(List.of(p.menuHandler.getOptions())));
        }
        if (p.sleeping) {
            out.add(new Outbound.Built(SLEEP_SCREEN, new byte[0]));
            out.add(new Outbound.SleepFatigue(p.sleepStateFatigue, Sleep.fatigueBytes(p.sleepStateFatigue)));
        }
        return out;
    }

    /** The other side's offer as {@code p} is shown it: each id as {@code getSafeItemId} has it (ActionSender.java:1766-1782). */
    private List<Outbound.Offered> offered(Player p, List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>(offer.size());
        for (Item i : offer) {
            out.add(new Outbound.Offered(WorldEntry.safeItemId(world, p, i.id, i.noted), i.amount, i.noted));
        }
        return out;
    }

    private static List<Outbound.Offered> shown(List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>(offer.size());
        for (Item i : offer) {
            out.add(new Outbound.Offered(i.id, i.amount, i.noted));
        }
        return out;
    }
}
