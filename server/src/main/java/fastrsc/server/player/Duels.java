package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Actions;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Duel;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Purpose;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;

/**
 * {@code PlayerDuelHandler} (handlers/PlayerDuelHandler.java) for the custom client: 103 (the request), 8 (the
 * options), 33 (the stake), 176 (the first screen accepted), 197 (declined) and 77 (the confirm screen
 * accepted), then the walk to the opponent and the fight; and {@code Duel.dropOnDeath}, the stake to the winner.
 */
final class Duels {

    /** {@code PlayerSettings.PRIVACY_BLOCK_DUEL_REQUESTS}. */
    private static final int BLOCK_DUEL = 3;
    /** {@code MessageType.INVENTORY}. */
    private static final int INVENTORY = 7;

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private final WorldEntry entry;
    private final IntFunction<Player> byIndex;
    fastrsc.server.combat.Combat combat;

    Duels(GameWorld world, Actions actions, Items items, WorldEntry entry, IntFunction<Player> byIndex) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.entry = entry;
        this.byIndex = byIndex;
    }

    /**
     * {@code resolveOpcode} for 197 (PayloadCustomParser.java:325-333): a duel decline while the player is in a
     * duel with someone else, else a recovery request.
     */
    static boolean isDecline(Player p) {
        Player other = p.duel.recipient;
        return other != null && other != p && p.duel.active;
    }

    /** {@code PlayerDuelHandler.busy} (PlayerDuelHandler.java:26-28). */
    private static boolean busy(Player p) {
        return p.inCombat() || p.busy || p.ranging() || p.accessingBank || p.trade.active;
    }

    private static boolean anyIronMan(Player p) {
        return p.ironMan >= 1 && p.ironMan <= 4;
    }

    private static void unset(Player p) {
        if (p != null) {
            p.duel.resetAll();
        }
    }

    /** {@code PlayerDuelHandler.process} (PlayerDuelHandler.java:30-75): the tests every duel packet goes through first. */
    void handle(Player p, fastrsc.server.protocol.Inbound.PlayerDuel b) {
        Player affected = p.duel.recipient;
        if (p == affected) {
            unset(p);
            unset(affected);
            return;
        }
        if (!world.config.game().memberWorld()) {
            unset(p);
            unset(affected);
            return;
        }
        if (anyIronMan(p)) {
            Items.message(p, "You are an Ironman. You stand alone.");
            unset(p);
            unset(affected);
            return;
        }
        if (p.duel.confirmAccepted && affected != null && affected.duel.confirmAccepted) {
            return;
        }
        if (busy(p) || fastrsc.server.npc.NpcAi.inWilderness(p.x, p.y)) {
            unset(p);
            unset(affected);
            return;
        }
        // Point.inModRoom (Point.java:264-266).
        if (p.inBounds(64, 1639, 80, 1643)) {
            Items.message(p, "You cannot duel in here!");
            unset(p);
            unset(affected);
            return;
        }
        switch (b.op()) {
            case PLAYER_DUEL -> request(p, b.targetPlayerID());
            case DUEL_FIRST_ACCEPTED -> acceptFirst(p);
            case DUEL_SECOND_ACCEPTED -> acceptSecond(p);
            case DUEL_DECLINED -> decline(p);
            case DUEL_OFFER_ITEM -> offer(p, b);
            case DUEL_FIRST_SETTINGS_CHANGED -> options(p, b);
            default -> throw new IllegalArgumentException("not a duel packet: " + b.op());
        }
    }

    /** PLAYER_DUEL (PlayerDuelHandler.java:77-145). */
    private void request(Player p, int index) {
        // World.getPlayer: an index past the list throws (PlayerDuelHandler.java:79, World.java:263-265).
        Player affected = byIndex.apply(index);
        if (affected == null || affected.duel.active || !p.withinRange(affected, 8) || p.duel.active) {
            p.duel.recipient = null;
            p.duel.resetAll();
            return;
        }
        if (anyIronMan(affected)) {
            Items.message(p, affected.username + " is an Ironman. " + (affected.male ? "He" : "She") + " stands alone.");
            unset(p);
            unset(affected);
            return;
        }
        int setting = affected.privacySetting(BLOCK_DUEL);
        boolean blockAll = setting == 2;
        boolean blockNonFriends = setting == 1;
        if ((blockAll || (blockNonFriends && !affected.friends.containsKey(p.usernameHash)) || affected.ignores.contains(p.usernameHash))
                && !p.isMod()) {
            return;
        }
        if (!affected.withinRange(p, 4) || !actions.movement.reach.canReach(p, affected)) {
            Items.message(p, "I'm not near enough");
            p.duel.resetAll();
            return;
        }
        if (!actions.movement.reach.path(p.x, p.y, affected.x, affected.y)) {
            Items.message(p, "There is an obstacle in the way");
            p.duel.resetAll();
            return;
        }
        p.duel.recipient = affected;
        if (!p.duel.active && affected.duel.recipient == p && !affected.duel.active) {
            actions.resetPath(p);
            p.duel.active = true;
            p.duel.clearOptions();
            actions.resetAllExceptDueling(p);
            actions.resetPath(affected);
            affected.duel.active = true;
            affected.duel.clearOptions();
            actions.resetAllExceptDueling(affected);
            p.send(new Outbound.DuelWindow(affected.index));
            affected.send(new Outbound.DuelWindow(p.index));
        } else {
            p.send(new Outbound.ServerMessage(0, INVENTORY, affected.duel.active ? affected.username + " is already in a duel"
                    : "Sending duel request"));
            int pLevel = ViewUpdater.combatLevel(world, p);
            int aLevel = ViewUpdater.combatLevel(world, affected);
            affected.send(new Outbound.ServerMessage(ViewUpdater.icon(world, p), INVENTORY,
                    p.username + " " + lvlDiffColour(aLevel - pLevel) + "(level-" + pLevel + ")@whi@ wishes to duel with you"));
        }
    }

    /** {@code Formulae.getLvlDiffColour} (Formulae.java:483-502). */
    static String lvlDiffColour(int diff) {
        if (diff < -9) {
            return "@red@";
        } else if (diff < -6) {
            return "@or3@";
        } else if (diff < -3) {
            return "@or2@";
        } else if (diff < 0) {
            return "@or1@";
        } else if (diff > 9) {
            return "@gre@";
        } else if (diff > 6) {
            return "@gr3@";
        } else if (diff > 3) {
            return "@gr2@";
        } else if (diff > 0) {
            return "@gr1@";
        }
        return "@whi@";
    }

    /** DUEL_FIRST_ACCEPTED (PlayerDuelHandler.java:146-163). */
    private void acceptFirst(Player p) {
        Player affected = p.duel.recipient;
        if (affected == null || busy(affected) || !p.duel.active || !affected.duel.active) {
            p.duel.resetAll();
            return;
        }
        p.duel.accepted = true;
        p.send(new Outbound.DuelAccept(false, p.duel.accepted));
        affected.send(new Outbound.DuelAccept(true, p.duel.accepted));
        if (affected.duel.accepted) {
            sendConfirm(p);
            sendConfirm(affected);
        }
    }

    /** DUEL_SECOND_ACCEPTED (PlayerDuelHandler.java:164-308): the screens closed, the rules applied, the walk to the opponent. */
    private void acceptSecond(Player p) {
        Player affected = p.duel.recipient;
        if (affected == null || busy(affected) || !p.duel.active || !affected.duel.active || !p.duel.accepted || !affected.duel.accepted) {
            p.duel.resetAll();
            return;
        }
        p.duel.confirmAccepted = true;
        if (!affected.duel.confirmAccepted) {
            return;
        }
        p.send(new Outbound.DuelClose());
        affected.send(new Outbound.DuelClose());
        Items.message(p, "Commencing Duel!");
        Items.message(affected, "Commencing Duel!");
        actions.resetAllExceptDueling(p);
        actions.resetAllExceptDueling(affected);
        if (!checkDuelItems(p) || !checkDuelItems(affected) || !stakeHeld(p) || !stakeHeld(affected)) {
            actions.resetAll(p);
            actions.resetAll(affected);
            return;
        }
        if (p.duel.options[Duel.NO_WEAPONS]) {
            if (world.config.custom().wantEquipmentTab()) {
                if (!unequipAll(p, affected) || !unequipAll(affected, p)) {
                    return;
                }
            } else {
                // The opponent's request names this player, which unequipItem never reads (Equipment.java:161-290).
                for (Player side : new Player[] {p, affected}) {
                    for (Item item : new ArrayList<>(side.inventory)) {
                        if (item.wielded) {
                            // Each comes off whatever unequip answers (PlayerDuelHandler.java:224, :231).
                            var _ = items.unequip(side, item, Items.Source.INVENTORY, true, false);
                        }
                    }
                }
                for (Player side : new Player[] {p, affected}) {
                    side.send(new Outbound.PlaySound("click"));
                    entry.sendInventory(side);
                    entry.sendEquipmentStats(side);
                }
            }
        }
        if (p.duel.options[Duel.NO_PRAYER]) {
            Prayers.reset(p);
            Prayers.reset(affected);
        }
        p.busy = true;
        affected.busy = true;
        actions.movement.walkToEntity(p, affected.x, affected.y);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, affected, 1) {
            @Override
            protected void run() {
                Player other = (Player) mob;
                player.busy = false;
                other.busy = false;
                actions.resetPath(player);
                if (!actions.movement.reach.canReach(player, other)) {
                    player.duel.resetAll();
                    return;
                }
                actions.resetPath(other);
                actions.resetAllExceptDueling(player);
                actions.resetAllExceptDueling(other);
                actions.movement.setLocation(player, other.x, other.y);
                player.setSprite(9);
                player.opponent = other;
                player.combatTimer = world.gameTime();
                other.setSprite(8);
                other.opponent = player;
                other.combatTimer = world.gameTime();
                // The lower combat level strikes first; at equal levels one draw on the pair's stream (PlayerDuelHandler.java:283-296).
                int mine = ViewUpdater.combatLevel(world, player);
                int theirs = ViewUpdater.combatLevel(world, other);
                Player attacker;
                Player opponent;
                if (mine > theirs) {
                    attacker = other;
                    opponent = player;
                } else if (theirs > mine) {
                    attacker = player;
                    opponent = other;
                } else if (world.streams.stream(Purpose.DUEL_FIRST, Purpose.duelPair(player.usernameHash, other.usernameHash))
                        .nextInt(2) == 1) {
                    attacker = player;
                    opponent = other;
                } else {
                    attacker = other;
                    opponent = player;
                }
                combat.startDuelFight(attacker, opponent);
            }
        };
    }

    /** The tab's every slot taken off for no weapons; a full inventory calls the duel off (PlayerDuelHandler.java:195-219). */
    @CheckResult
    private boolean unequipAll(Player side, Player other) {
        for (int i = 0; i < Player.EQUIPMENT_SLOTS; i++) {
            Item item = side.equipment[i];
            if (item != null && !items.unequip(side, item, Items.Source.EQUIPMENT, true, false)) {
                side.duel.resetAll();
                Items.message(side, "Your inventory is full and you can't unequip your items. Cancelling duel.");
                Items.message(other, "Your opponent needs to clear his inventory. Cancelling duel.");
                return false;
            }
        }
        return true;
    }

    /** {@code Duel.checkDuelItems} (Duel.java:158-167): each staked item still in the inventory's last stack of it. */
    private static boolean checkDuelItems(Player p) {
        for (Item i : p.duel.offer) {
            int idx = Items.lastIndexById(p, i.id, i.noted);
            if (idx == -1 || p.inventory.get(idx).amount < i.amount) {
                return false;
            }
        }
        return true;
    }

    /**
     * Every stake of an id together against what the player holds of it: the inventory's stacks of that notedness, and
     * on a tab world the worn item for an un-noted one, which {@link #dropOnDeath} pays from. {@code checkDuelItems} tests
     * each entry alone against the inventory's last stack (Duel.java:158-167), so one item held covers as many entries of
     * it as were offered, eight at most, and the winner is paid one. A deliberate deviation (design §2, D-duel-stakes).
     */
    private boolean stakeHeld(Player p) {
        java.util.Map<Long, Long> staked = new java.util.HashMap<>();
        for (Item i : p.duel.offer) {
            staked.merge(((long) i.id << 1) | (i.noted ? 1 : 0), (long) i.amount, Long::sum);
        }
        for (var e : staked.entrySet()) {
            int id = (int) (e.getKey() >> 1);
            boolean noted = (e.getKey() & 1) == 1;
            long held = Items.countId(p, id, noted);
            if (!noted && world.config.custom().wantEquipmentTab()) {
                int slot = Items.equipmentSlotOf(p, id);
                held += slot == -1 ? 0 : p.equipment[slot].amount;
            }
            if (e.getValue() > held) {
                return false;
            }
        }
        return true;
    }

    /** DUEL_DECLINED (PlayerDuelHandler.java:309-319). */
    private void decline(Player p) {
        Player affected = p.duel.recipient;
        if (affected == null || busy(affected) || !p.duel.active || !affected.duel.active) {
            p.duel.resetAll();
            return;
        }
        Items.message(affected, "Other player left duel screen");
        p.duel.resetAll();
    }

    /** DUEL_OFFER_ITEM (PlayerDuelHandler.java:320-402): the stake replaced, up to eight items, each refused as upstream refuses it. */
    private void offer(Player p, fastrsc.server.protocol.Inbound.PlayerDuel b) {
        Player affected = p.duel.recipient;
        Duel d = p.duel;
        if (affected == null || busy(affected) || !d.active || !affected.duel.active || (d.accepted && affected.duel.accepted)
                || d.confirmAccepted || affected.duel.confirmAccepted) {
            d.resetAll();
            return;
        }
        d.accepted = false;
        d.confirmAccepted = false;
        affected.duel.accepted = false;
        affected.duel.confirmAccepted = false;
        d.offer.clear();
        int count = b.duelCount();
        int[] ids = b.duelCatalogIDs();
        int[] amounts = b.duelAmounts();
        boolean[] noted = b.duelNoted();
        int itemCount = Math.min(count, 8);
        for (int i = 0; i < itemCount; i++) {
            int id = ids[i];
            int amount = amounts[i];
            if (amount < 1) {
                continue;
            }
            if (noted[i] && !world.config.bank().wantBankNotes()) {
                Items.message(p, "Notes can no longer be staked with other players.");
                Items.message(p, "You may either deposit it in the bank or sell to a shop instead.");
                sendOpponentItems(p);
                continue;
            }
            ItemDef def = items.def(id);
            if (def.isUntradable() && !world.config.retro().canOfferUntradeables()) {
                Items.message(p, "This object cannot be added to a duel offer");
                sendOpponentItems(p);
                continue;
            }
            if (id > affected.profile.maxItemId()) {
                Items.message(p, "The other player is unable to receive the staked object");
                sendOpponentItems(p);
                continue;
            }
            // The staker reads both lines; the other side reads neither (PlayerDuelHandler.java:366-375).
            boolean optedOut = p.cache.containsKey("cert_optout");
            boolean otherOptedOut = affected.cache.containsKey("cert_optout");
            if (Items.isCert(id) && (optedOut || otherOptedOut)) {
                if (optedOut) {
                    Items.message(p, "You have opted out of dueling certs with other players");
                }
                if (otherOptedOut) {
                    Items.message(p, "The other player has opted out of dueling certs with players");
                }
                sendOpponentItems(p);
                continue;
            }
            if (def.name().toLowerCase().contains("-rune") && !d.options[Duel.NO_MAGIC]) {
                d.options[Duel.NO_MAGIC] = true;
                affected.duel.options[Duel.NO_MAGIC] = true;
                Items.message(p, "When runes are staked, magic can't be used during the duel");
                Items.message(affected, "When runes are staked, magic can't be used during the duel");
                p.send(new Outbound.DuelSettings(d.options.clone()));
                affected.send(new Outbound.DuelSettings(affected.duel.options.clone()));
                continue;
            }
            int invCount = Items.countId(p, id, noted[i]);
            int duelCount = d.countOffered(id);
            if (amount > invCount - duelCount) {
                // The worn copy stands in for one entry, once every copy carried is offered; upstream lets it stand in
                // for every further entry of 1 (PlayerDuelHandler.java:386-395). A deliberate deviation (design §2, D-duel-stakes).
                if (!(world.config.custom().wantEquipmentTab() && amount == 1 && duelCount == invCount && items.hasEquipped(p, id))) {
                    d.resetAll();
                    return;
                }
            }
            offerAdd(d, new Item(id, amount, noted[i], false));
        }
        sendOpponentItems(affected);
        sendOpponentItems(p);
    }

    /** {@code ItemContainer.add} for a stake (ItemContainer.java:24-46): stacks merge, a single takes amount 1. */
    private void offerAdd(Duel d, Item item) {
        if (item.amount <= 0 || d.offer.size() >= Duel.OFFER_SLOTS) {
            return;
        }
        ItemDef def = items.def(item.id);
        if (def.isStackable() || item.noted) {
            for (Item existing : d.offer) {
                if (existing.id == item.id && existing.noted == item.noted && existing.amount < Integer.MAX_VALUE) {
                    existing.setAmount(existing.amount + item.amount);
                    return;
                }
            }
        } else if (item.amount > 1) {
            item.setAmount(1);
        }
        d.offer.add(item);
    }

    /** DUEL_FIRST_SETTINGS_CHANGED (PlayerDuelHandler.java:403-452): both sides' options, runes staked forbidding magic. */
    private void options(Player p, fastrsc.server.protocol.Inbound.PlayerDuel b) {
        Player affected = p.duel.recipient;
        Duel d = p.duel;
        if (affected == null || busy(affected) || !d.active || !affected.duel.active || (d.confirmAccepted && affected.duel.confirmAccepted)
                || d.confirmAccepted || affected.duel.confirmAccepted) {
            d.resetAll();
            return;
        }
        d.confirmAccepted = false;
        d.accepted = false;
        affected.duel.confirmAccepted = false;
        affected.duel.accepted = false;
        int[] sent = {b.disallowRetreat(), b.disallowMagic(), b.disallowPrayer(), b.disallowWeapons()};
        for (int i = 0; i < 4; i++) {
            boolean on = sent[i] == 1;
            d.options[i] = on;
            affected.duel.options[i] = on;
        }
        for (Player side : new Player[] {p, affected}) {
            for (Item item : side.duel.offer) {
                if (items.def(item.id).name().toLowerCase().contains("-rune") && !d.options[Duel.NO_MAGIC]) {
                    d.options[Duel.NO_MAGIC] = true;
                    affected.duel.options[Duel.NO_MAGIC] = true;
                    Items.message(p, "When runes are staked, magic can't be used during the duel");
                    Items.message(affected, "When runes are staked, magic can't be used during the duel");
                }
            }
        }
        p.send(new Outbound.DuelSettings(d.options.clone()));
        affected.send(new Outbound.DuelSettings(affected.duel.options.clone()));
    }

    /** {@code sendDuelOpponentItems} (ActionSender.java:345-376): the other side's stake, each id past the client's highest a placeholder. */
    private void sendOpponentItems(Player p) {
        Player with = p.duel.recipient;
        if (with == null) {
            return;
        }
        List<Outbound.Offered> shown = new ArrayList<>(with.duel.offer.size());
        for (Item i : with.duel.offer) {
            int id = WorldEntry.safeItemId(world, p, i.id, i.noted);
            if (i.noted && !p.profile.notedItems()) {
                Items.questMessage(p, String.format("@whi@Other player is staking @gre@%d @yel@%s", i.amount, items.def(i.id).name()));
            }
            shown.add(new Outbound.Offered(id, i.amount, i.noted));
        }
        p.send(new Outbound.DuelOpponentItems(shown, world.config.bank().wantBankNotes()));
    }

    /** {@code sendDuelConfirmScreen} (ActionSender.java:258-312): an authentic client is told of each noted item staked against it. */
    private void sendConfirm(Player p) {
        Player with = p.duel.recipient;
        if (with == null) {
            return;
        }
        if (!p.profile.notedItems()) {
            for (Item i : with.duel.offer) {
                if (i.noted) {
                    Items.questMessage(p, String.format("@ran@Please Confirm: @whi@Other player is staking @gre@%d @yel@%s", i.amount,
                            items.def(i.id).name()));
                }
            }
        }
        p.send(new Outbound.DuelConfirm(with.username, shown(with.duel.offer), shown(p.duel.offer), world.config.bank().wantBankNotes(),
                p.duel.options.clone()));
    }

    private static List<Outbound.Offered> shown(List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>(offer.size());
        for (Item i : offer) {
            out.add(new Outbound.Offered(i.id, i.amount, i.noted));
        }
        return out;
    }

    /**
     * {@code Duel.dropOnDeath} (Duel.java:169-203): each staked item from the inventory's last stack of it onto
     * the tile, the opponent's. A stake no longer carried is missing. The death log's row lists what dropped
     * (Duel.java:170, :187, :195-196). Both saved.
     * <p>
     * On a tab world a stake worn since it was offered is taken from the worn item and dropped, whole stacks too. Upstream
     * clears a single worn one's shown slot and then fails to remove it, as {@code Equipment.remove} looks for an item id
     * the stake never had (Equipment.java:118-125), so the loser keeps a stake it wielded mid-fight. A deliberate deviation (design §2, D-duel-stakes).
     */
    void dropOnDeath(Player p) {
        Player opponent = p.duel.recipient;
        if (opponent == null && !p.duel.offer.isEmpty()) {
            throw new IllegalStateException("a duel with a stake has no opponent: both are cleared together (Duel.java:169-203 would throw a NullPointerException)");
        }
        Death.DeathLog deathLog = new Death.DeathLog(p, opponent, true);
        for (Item item : p.duel.offer) {
            int idx = Items.lastIndexById(p, item.id, item.noted);
            Item carried = idx == -1 ? null : p.inventory.get(idx);
            if (carried == null || item.amount > carried.amount) {
                int slot = item.noted || !world.config.custom().wantEquipmentTab() ? -1 : Items.equipmentSlotOf(p, item.id);
                Item worn = slot == -1 ? null : p.equipment[slot];
                if (worn != null && worn.amount >= item.amount && items.equipmentRemove(p, worn, item.amount, true) != -1) {
                    deathLog.dropped(item.id, items.def(item.id).name(), item.amount);
                    world.left(world.dropItem(item.id, item.amount, false, opponent, p.x, p.y, false, 200), p, fastrsc.server.audit.AuditLog.STAKE);
                    continue;
                }
                world.log("Missing staked item [" + item.id + ", " + item.amount + "] from = " + p.username + "; to = "
                        + (opponent == null ? null : opponent.username) + ";");
            } else {
                items.removeInventoryItem(p, carried, item.amount);
                deathLog.dropped(item.id, items.def(item.id).name(), item.amount);
                world.left(world.dropItem(item.id, item.amount, item.noted, opponent, p.x, p.y, false, 200), p, fastrsc.server.audit.AuditLog.STAKE);
            }
        }
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, opponent, deathLog.message());
        if (opponent != null) {
            world.saveTogether.accept(p, opponent);
        }
    }
}
