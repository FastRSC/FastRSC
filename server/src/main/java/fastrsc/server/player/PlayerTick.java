package fastrsc.server.player;

import fastrsc.server.Settings;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.Frame;

/**
 * A player's part of the tick: {@code Player.processTick} (Player.java:2413-2423), its packets, walk-to
 * action, events, step and message queue; and {@code Player.processLogout} (Player.java:2453-2465).
 */
public final class PlayerTick {

    private final GameWorld world;
    private final Packets packets;
    private final Walking walking;
    private final fastrsc.server.action.Actions actions;
    private final boolean testCapability;

    public PlayerTick(GameWorld world, Settings settings, WorldEntry entry, java.util.function.IntFunction<Player> byIndex,
            java.util.function.Predicate<Player> online, java.util.function.Consumer<Player> save) {
        this.world = world;
        this.testCapability = settings.testCapability();
        this.walking = new Walking(world);
        this.actions = new fastrsc.server.action.Actions(
                new fastrsc.server.action.Movement(world, walking, new fastrsc.server.npc.Pathing(world)));
        this.packets = new Packets(world, settings, entry, walking, actions, byIndex, online, save);
    }

    public fastrsc.server.action.Actions actions() {
        return actions;
    }

    public fastrsc.server.combat.Combat combat() {
        return packets.combat();
    }

    public Packets packets() {
        return packets;
    }

    /** Phase 6, {@code World.processGlobalMessageQueue}, over the players in world-list order. */
    public void processGlobalMessages(java.util.List<Player> players) {
        packets.globalChat().process(players);
    }

    /**
     * {@code guardPlayer(player, "tick processing", processTick)} (Server.java:673-685): what the tick throws (a packet the
     * parser throws on, a walk-to action, the step) skips the rest of the player's tick, the packets behind it left for the
     * next; three such ticks in a row ask the player to leave once any fight ends. A tick that runs through clears the
     * count. A refusal of the port ({@link fastrsc.server.NotBuilt}) in the tick's other work, contained, is such a failure.
     */
    public void process(Player p) {
        guard(p, "tick processing", () -> processTick(p), true);
    }

    /**
     * {@code work}, and what it throws counted against the player as a
     * failed tick, the rest of the tick going on with the next player.
     *
     * <p>Only the tick's own processing clears the count, and the third failed tick in a row also drops the connection,
     * so the player's events run again and it leaves as a disconnected one does, a
     * deliberate deviation (design §2, U8).
     */
    public void guard(Player p, String stage, Runnable work, boolean clears) {
        try {
            work.run();
            if (clears) {
                p.failedTicks = 0;
            }
        } catch (UnsupportedOperationException e) {
            world.notBuilt.contain(e, fastrsc.server.NotBuilt.who(p), "its " + stage);
            failed(p, stage, e.getMessage());
        } catch (fastrsc.server.protocol.MalformedPacket e) {
            failed(p, stage, e.getMessage());
        } catch (RuntimeException e) {
            failed(p, stage, e + " at " + java.util.Arrays.stream(e.getStackTrace()).limit(6).map(String::valueOf)
                    .collect(java.util.stream.Collectors.joining(" < ")));
        }
    }

    private void failed(Player p, String stage, String why) {
        world.metrics.engineException();
        p.failedTicks++;
        world.log("Exception during " + stage + " for player " + p.username + " (" + p.failedTicks
                + " tick(s) in a row), skipping them for this tick: " + why);
        if (p.failedTicks >= FAILED_TICKS_BEFORE_KICK) {
            p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.ERROR, "three failed ticks");
            if (!p.connectionClosed) {
                p.connectionClosed = true;
                dropConnection.accept(p);
            }
        }
    }

    /** Closes the player's connection, the server's side of {@code connectionClosed}. */
    public java.util.function.Consumer<Player> dropConnection = p -> {};
    /** Closes a hosted player's seat, telling its engine why (EngineFrames' {@code CLOSED_*}). D-hosted-engine. */
    public java.util.function.ObjIntConsumer<Player> dropHosted = (p, code) -> {};

    /** {@code Server.FAILED_TICKS_BEFORE_KICK} (Server.java:668). */
    private static final int FAILED_TICKS_BEFORE_KICK = 3;

    private void processTick(Player p) {
        if (testCapability) {
            followTarget(p);
        }
        // processIncomingPackets: nothing once the connection is gone (Player.java:2475-2477).
        if (!p.connectionClosed) {
            for (Frame f; (f = p.incoming.poll()) != null; ) {
                try {
                    packets.handle(p, f);
                } catch (UnsupportedOperationException e) {
                    // Contained, the packet's action alone fails, as a plugin's does (PluginHandler.java:254-272); the
                    // packets behind it are handled.
                    world.notBuilt.contain(e, fastrsc.server.NotBuilt.who(p), "packet " + f.opcode());
                } catch (fastrsc.server.protocol.MalformedPacket e) {
                    if (!(p.attached.isEmpty() ? p.hosted : f.hosted())) {
                        throw e;
                    }
                    if (!p.attached.isEmpty()) {
                        // A seat beside another session closes alone, its commands still queued dropped, and the
                        // character plays on: a deliberate deviation (design §2, D-attach).
                        world.log("A malformed command from hosted player " + p.username + ", its seat closed: " + e.getMessage());
                        p.incoming.removeIf(Frame::hosted);
                        dropHosted.accept(p, fastrsc.server.net.EngineFrames.CLOSED_MALFORMED);
                        continue;
                    }
                    // A hosted command the server cannot read closes its seat alone, the rest of its queue dropped, and
                    // the player leaves as a lost connection does, a deliberate deviation (design §2, D-hosted-engine).
                    world.log("A malformed command from hosted player " + p.username + ", its seat closed: " + e.getMessage());
                    p.connectionClosed = true;
                    p.incoming.clear();
                    dropHosted.accept(p, fastrsc.server.net.EngineFrames.CLOSED_MALFORMED);
                    p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.ERROR, "malformed command");
                    break;
                }
            }
        }
        actions.executeWalkToAction(p);
        world.events.runPlayer(p);
        // GameStateUpdater.movePlayer (GameStateUpdater.java:1381-1398): with want_custom_walking_speed the step is the
        // between-ticks pass's instead.
        if (!(p.unregistering && p.loggedIn)) {
            if (!world.config.game().wantCustomWalkSpeed()) {
                updatePosition(p);
            }
            if (p.appearanceChanged) {
                p.appearanceId++;
            }
        }
        // processMessageQueue: one private message, then the trade offers (GameStateUpdater.java:1328-1372).
        packets.friends().processMessageQueue(p);
        packets.trades().sendOfferUpdate(p);
    }

    /**
     * The reference's embedded-only {@code processFollowTarget} (reference Player.java:2431-2439 at {@code b62470c93}), which
     * its test command {@code ::follow} sets up: the player teleported, out of any fight, onto the tile of the online player
     * it names whenever it stands elsewhere, before its packets.
     */
    private void followTarget(Player p) {
        if (!(p.attributes.get("follow_target") instanceof String name)) {
            return;
        }
        Player target = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
        if (target == null || target == p) {
            return;
        }
        if (p.x == target.x && p.y == target.y) {
            return;
        }
        walking.teleport(p, target.x, target.y, false);
    }

    /** {@code Player.updatePosition} (Player.java:2425-2451): the step, then the face and the follow's end. */
    private void updatePosition(Player p) {
        fastrsc.server.model.Npc npc = p.interactingNpc;
        fastrsc.server.model.Npc.Interaction interaction = p.npcInteraction;
        var game = world.config.game();
        if (p.stepDue(world.gameTime(), game.wantCustomWalkSpeed(), game.walkingTick())) {
            walking.step(p);
        }
        actions.afterStep(p, npc, interaction);
    }

    /**
     * {@code Server.run}'s pass between ticks with {@code want_custom_walking_speed}, for one player: its position, then
     * its walk-to action (Server.java:782-791).
     */
    public void customWalk(Player p) {
        updatePosition(p);
        actions.executeWalkToAction(p);
    }

    /**
     * {@code Player.processLogout}: the unregister request decided ({@code UnregisterRequest.executeUnregisterRequest},
     * UnregisterRequest.java:47-80), then {@code World.unregisterPlayer} once. True when the player logged
     * out this tick: the logout confirm has been written straight to the connection, which then closes
     * ({@code ActionSender.sendLogoutRequestConfirm}, ActionSender.java:1130-1152), so what the tick queued
     * for the player never goes out.
     */
    public boolean processLogout(Player p) {
        if (p.unregisterRequested) {
            p.unregisterRequested = false;
            if (p.unregisterForce == Player.Force.FORCED || p.canLogout(world)) {
                p.requestTaken();
                updateCacheTimersForLogout(p);
                world.sleep.alertQueuedSleepwordCancelledByLogout(p);
                p.unregistering = true;
            } else if (p.unregisterForce == Player.Force.WAIT_UNTIL_COMBAT_ENDS) {
                p.requestTaken();
                if (p.unregisterEvent == null) {
                    waitOutTheFight(p);
                }
            } else {
                // FAIL_IN_COMBAT: refused, and a client from 115 on is told (UnregisterRequest.java:74-78).
                p.send(new fastrsc.server.protocol.Outbound.CantLogout());
                p.requestRefused();
            }
        }
        if (p.unregistering && p.loggedIn && !p.logoutQueued) {
            logout(p);
            return true;
        }
        return false;
    }

    /**
     * The "Unregister Player" event (UnregisterRequest.java:52-71): every tick of the player's own, a forced
     * unregister once the player could log out, or a minute on out of a duel, or ten minutes on at all.
     * A {@code DelayedEvent} of 500 ms, so a tick at any length up to 500 ms and one beyond.
     */
    private void waitOutTheFight(Player p) {
        long start = world.gameTime();
        long ticks = (int) Math.ceil(500.0 / world.gameTick);
        fastrsc.server.event.GameEvent e = new fastrsc.server.event.GameEvent(p, "Unregister Player",
                fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE, ticks) {
            @Override
            protected void run() {
                long waited = world.gameTime() - start;
                if (p.canLogout(world) || (!(p.inCombat() && p.duel.active) && waited > 60000) || waited > 600000) {
                    p.unregister(Player.Force.FORCED);
                    stop();
                }
            }
        };
        p.unregisterEvent = e;
        world.events.add(e);
    }

    /** {@code Player.updateCacheTimersForLogout} (Player.java:1011-1021). */
    private void updateCacheTimersForLogout(Player p) {
        long total = p.cache.get("total_played") instanceof Long l ? l : 0L;
        p.cache.put("total_played", total + world.gameTime() - p.sessionStart);
        p.sessionStart = world.gameTime();
        if (p.skulled()) {
            updateSkullRemaining(p);
        }
        if (p.chargeEvent != null) {
            updateChargeRemaining(p);
        }
        if (world.config.custom().wantOpenpkPoints()) {
            p.cache.put("openpk_points", p.openPkPoints);
        }
        p.cache.put("last_spell_cast", p.lastSpellCast);
    }

    /** {@code updateSkullRemaining} (Player.java:995-1001): the skull's time left, as its event counts it. */
    private void updateSkullRemaining(Player p) {
        // Cache.getLong throws on a missing or non-Long key, and the logout stage fails with it.
        long remaining = CacheRead.getLong(p, "skull_remaining");
        long left = p.skullEvent.ticksBeforeRun() * (long) world.gameTick;
        if (remaining <= 0) {
            p.cache.remove("skull_remaining");
        } else if (left > 0) {
            p.cache.put("skull_remaining", left);
        }
    }

    /** {@code updateChargeRemaining} (Player.java:1003-1009): the charge's time left, as its event counts it. */
    private void updateChargeRemaining(Player p) {
        // Cache.getLong throws on a missing or non-Long key, and the logout stage fails with it.
        long remaining = CacheRead.getLong(p, "charge_remaining");
        long left = p.chargeEvent.ticksBeforeRun() * (long) world.gameTick;
        if (remaining <= 0) {
            p.cache.remove("charge_remaining");
        } else if (left > 0) {
            p.cache.put("charge_remaining", left);
        }
    }

    /** {@code Point.inMageArenaLogOutZone} (Point.java:434-455), its empty eighth box included. */
    private static boolean inMageArenaLogOutZone(Player p) {
        int bottom = 141;
        return p.inBounds(221, 113, 235, bottom) || p.inBounds(220, 114, 220, bottom) || p.inBounds(218, 116, 219, bottom)
                || p.inBounds(217, 117, 217, bottom) || p.inBounds(215, 118, 216, bottom) || p.inBounds(214, 119, 214, bottom)
                || p.inBounds(213, 120, 213, bottom) || p.inBounds(236, 114, 236, bottom) || p.inBounds(237, 115, 239, bottom)
                || p.inBounds(240, 117, 240, bottom) || p.inBounds(241, 118, 241, bottom) || p.inBounds(242, 120, 242, bottom)
                || p.inBounds(243, 122, 243, bottom) || p.inBounds(244, 123, 244, bottom) || p.inBounds(245, 127, 241, 130)
                || p.inBounds(245, 137, 241, bottom);
    }

    /** {@code Player.teleport(x, y, false)} out of combat (Player.java:2932-2950), without its world info. */
    private void logoutTeleport(Player p, int x, int y) {
        Walking.morphWalk(world, p, x, y);
        p.appearanceChanged = true;
        p.teleporting = true;
        p.x = x;
        p.y = y;
        p.lastMoved = world.gameTime();
        world.regions.moved(p);
        Walking.reset(world, p);
    }

    /**
     * {@code World.unloadPlayers}'s logout of a player still in the world (World.java:432-437, :863-880): the confirm alone
     * on the player's frames, then what a logout resets; nothing for a player already logged out.
     */
    public void logoutNow(Player p) {
        if (!p.logoutQueued) {
            logout(p);
        }
    }

    /** {@code Player.logout} (Player.java:2718-2764). */
    private void logout(Player p) {
        // World.unregisterPlayer takes a scenery morph back before the player's logout (World.java:876-877).
        if (p.sceneryMorph >= 0) {
            world.sceneryMorphReset.accept(p);
        }
        p.out.discard();
        for (Player.Attached a : p.attached) {
            a.out.discard();
        }
        p.send(new fastrsc.server.protocol.Outbound.LogoutConfirm());
        // The confirm is written alone and the channel closed behind it (ActionSender.java:1130-1153), so
        // what the resets queue for this player is never written, nor ISAAC-encoded. Every session of the character is
        // sent its confirm and closed, a deliberate deviation (design §2, D-attach).
        byte[] confirm = p.out.take();
        byte[][] confirms = new byte[p.attached.size()][];
        for (int i = 0; i < confirms.length; i++) {
            confirms[i] = p.attached.get(i).out.take();
        }
        actions.resetAll(p);
        // A player unregistered in a fight, by force or with a menu open, has the fight ended, its opponent's side too
        // (Player.java:2730-2733).
        if (p.opponent != null) {
            world.resetCombat.accept(p);
        }
        p.out.discard();
        p.out.raw(confirm);
        for (int i = 0; i < confirms.length; i++) {
            p.attached.get(i).out.discard();
            p.attached.get(i).out.raw(confirms[i]);
        }
        // The last opponent is forgotten, and its own last opponent if that is this account (Player.java:2735-2740;
        // Player.equals, :1032-1038). An NPC the player left before that one keeps the account, which its roam knows
        // again after a relogin (NpcBehavior.java:119).
        fastrsc.server.model.Mob last = p.lastOpponent;
        if (last != null && last.lastOpponent instanceof Player back && back.usernameHash == p.usernameHash) {
            last.lastOpponent = null;
        }
        p.lastOpponent = null;
        // The path stays: only a follow's reset clears it (Mob.java:661), so until the logout save lands the player
        // walks on, as want_custom_walking_speed's polls before that save show.
        // A player on a fishing trawler is taken off it, its failure counted and put ashore (Player.java:2726,
        // :2741-2743): content's.
        world.fishingTrawlerLogout.accept(p);
        // The Mage Arena and Iban's chamber put a player who logs out there elsewhere (Player.java:2753-2758).
        // The world info this teleport sends is queued behind the confirm on a closing channel, so never written.
        if (inMageArenaLogOutZone(p)) {
            logoutTeleport(p, 228, 109);
        }
        if (p.inBounds(794, 3463, 807, 3475)) {
            logoutTeleport(p, 791, 3469);
        }
        // Unregistering, the player is no longer online to the party: it is dropped from it untold (Party.java:61-67).
        if (p.party != null) {
            packets.parties.removePlayer(p.party, p.username);
        }
        // The kitten's growth and the gnome ball's progress, as the session's attributes hold them, else 0
        // (Player.java:2754-2760; Entity.getAttribute, Entity.java:84-90).
        for (String key : new String[] {"kitten_events", "kitten_hunger", "kitten_loneliness", "gnomeball_goals", "gnomeball_npc"}) {
            Object held = p.attributes.get(key);
            p.cache.put(key, held != null ? (int) (Integer) held : 0);
        }
        p.logoutQueued = true;
    }
}
