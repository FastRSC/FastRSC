package fastrsc.content.api.util;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.StaffIndex;
import fastrsc.server.staff.SanctionReach;

/**
 * The rank test of a staff action on a target who is not online on the staff member's world. Upstream tests the rank
 * only of a target its world holds ({@code !targetPlayer.isDefaultUser() && … player.getGroupID() >=
 * targetPlayer.getGroupID()}, Moderator.java:1240-1245, PlayerModerator.java:409-412, SuperModerator.java:555-558,
 * :657-660), so a moderator bans or mutes an administrator who is offline. Here the same test is made on the target's
 * stored group wherever the target is, a deliberate deviation (design §2, U165): a deployment's other worlds make
 * "offline here" the common case, and a ban from one of them logs the target out.
 */
public final class StaffRank {

    private StaffRank() {}

    /**
     * Whether {@code username}'s stored character is staff of {@code staff}'s rank or above (a lower group is a higher
     * rank), other than {@code staff}'s own; false for a name with no character in the realm. For a target not online on
     * {@code staff}'s world only: one online here is tested on its group in play, as upstream's command tests it, and
     * the stored group can lag that until the character's next save.
     */
    public static boolean protects(Player staff, String username) {
        StaffIndex.Entry e = staff.getWorld().engine().staffIndex.lowerEquals(username);
        return e != null && e.id != staff.getDatabaseID() && SanctionReach.protects(staff.getGroupID(), e.groupId);
    }

    /**
     * Whether {@code staff} may not change a stored sanction of {@code kind} ending {@code stored} (-1 for good, 0 for none,
     * else wall ms) to one ending {@code end} (-1 for good, 0 to lift): one they could not give, below the kind's limits,
     * is neither lifted nor shortened by them, as on the website ({@link SanctionReach}), a deliberate deviation (design §2, D-sanction-reach).
     */
    public static boolean outOfReach(Player staff, SanctionReach.Kind kind, long stored, long end) {
        long now = staff.getWorld().wallTime();
        return SanctionReach.refused(kind, staff.getGroupID(), stored, end == 0 ? now : end, now);
    }

    /** A staff command's answer when the store cannot be read for a sanction's reach: the command changes nothing. */
    public static final String UNREAD = "The database is out of reach: nothing was changed.";

    /**
     * {@code then} with those of {@code usernames} whose mute, the later of its regular and global ones, {@code staff} may
     * not change to one ending {@code end} ({@link #outOfReach}), by the name lowered: none for staff at or above the
     * limits. A player not online on {@code staff}'s world is read in the store, so a mute made on another world or the
     * website counts before the world's staff index has it, off the game thread ({@link #read}): a store that fails is
     * {@code refuse}d with {@link #UNREAD}, and {@code then} does not run. As it is answered each name is tested on the
     * world's own view too, a player online here on its mute in play, any other on the later of the store's and the staff
     * index's, so a sanction made meanwhile counts; and the command takes its turn in the world's sanction queue ({@link #inTurn}).
     */
    public static void mutesOutOfReach(Player staff, java.util.Collection<String> usernames, long end, java.util.function.Consumer<String> refuse,
            java.util.function.Consumer<java.util.Set<String>> then) {
        inTurn(staff, refuse, then, (refused, answer) -> {
            if (SanctionReach.spares(SanctionReach.Kind.MUTE, staff.getGroupID())) {
                answer.accept(new java.util.HashSet<>());
                return;
            }
            java.util.List<String> notHere = new java.util.ArrayList<>();
            for (String name : usernames) {
                if (staff.getWorld().getPlayer(fastrsc.content.api.util.rsc.DataConversions.usernameToHash(name)) == null) {
                    notHere.add(name);
                }
            }
            java.util.function.Consumer<java.util.Map<String, CharacterStore.Sanctions>> rest = read -> {
                java.util.Set<String> out = new java.util.HashSet<>();
                for (String name : usernames) {
                    if (outOfReach(staff, SanctionReach.Kind.MUTE, muteHere(staff, name, read.get(lower(name))), end)) {
                        out.add(lower(name));
                    }
                }
                answer.accept(out);
            };
            if (notHere.isEmpty()) {
                rest.accept(java.util.Map.of());
                return;
            }
            read(staff, () -> staff.getWorld().engine().sql.store().sanctions(notHere), "the mutes a staff command reaches", refused, rest);
        });
    }

    /**
     * The later of {@code name}'s regular and global mute as {@code staff}'s world holds it now: in play for a player online
     * here, else the later of {@code stored} (null for none read) and the world's staff index.
     */
    private static long muteHere(Player staff, String name, CharacterStore.Sanctions stored) {
        Player p = staff.getWorld().getPlayer(fastrsc.content.api.util.rsc.DataConversions.usernameToHash(name));
        long mute = 0;
        if (p != null) {
            for (String key : new String[]{"mute_expires", "global_mute"}) {
                mute = SanctionReach.later(mute, p.getCache().hasKey(key) ? p.getCache().getLong(key) : 0);
            }
            return mute;
        }
        if (stored != null) {
            mute = SanctionReach.later(stored.muteExpires(), stored.globalMute());
        }
        StaffIndex.Entry e = staff.getWorld().engine().staffIndex.lowerEquals(name);
        if (e != null) {
            mute = SanctionReach.later(mute, SanctionReach.later(end(e.muteExpires), end(e.globalMute)));
        }
        return mute;
    }

    /** A mute key's value as an end: -1 for good, 0 for none or a value that is no number, else wall ms. */
    private static long end(StaffIndex.CacheValue v) {
        if (v == null || v.value() == null) {
            return 0;
        }
        try {
            return Long.parseLong(v.value().trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    /**
     * {@code then} with those of {@code usernames} whose ban {@code staff} may not change to one ending {@code end}
     * ({@link #outOfReach}), by the name lowered, each the later of the store's and the world's staff index's as it is
     * answered, read and taking its turn as {@link #mutesOutOfReach}'s: none for staff at or above the limits.
     */
    public static void bansOutOfReach(Player staff, java.util.Collection<String> usernames, long end, java.util.function.Consumer<String> refuse,
            java.util.function.Consumer<java.util.Set<String>> then) {
        inTurn(staff, refuse, then, (refused, answer) -> {
            if (SanctionReach.spares(SanctionReach.Kind.BAN, staff.getGroupID()) || usernames.isEmpty()) {
                answer.accept(new java.util.HashSet<>());
                return;
            }
            read(staff, () -> staff.getWorld().engine().sql.store().sanctions(usernames), "the bans a staff command reaches", refused, read -> {
                java.util.Set<String> out = new java.util.HashSet<>();
                for (String name : usernames) {
                    CharacterStore.Sanctions s = read.get(lower(name));
                    StaffIndex.Entry e = staff.getWorld().engine().staffIndex.lowerEquals(name);
                    long banned = SanctionReach.later(s == null ? 0 : s.banned(), e == null ? 0 : e.banned);
                    if (outOfReach(staff, SanctionReach.Kind.BAN, banned, end)) {
                        out.add(lower(name));
                    }
                }
                answer.accept(out);
            });
        });
    }

    /**
     * {@code then} with whether {@code staff} may not change {@code host}'s IP ban or IP mute ({@code kind}) to one ending
     * {@code end} ({@link #outOfReach}), as the store holds it and the world holds it as it is answered, read and taking its
     * turn as {@link #mutesOutOfReach}'s: false for staff at or above the limits.
     */
    public static void ipOutOfReach(Player staff, SanctionReach.Kind kind, String host, long end, java.util.function.Consumer<String> refuse,
            java.util.function.Consumer<Boolean> then) {
        boolean mute = kind == SanctionReach.Kind.IP_MUTE;
        inTurn(staff, refuse, then, (refused, answer) -> {
            if (SanctionReach.spares(kind, staff.getGroupID())) {
                answer.accept(false);
                return;
            }
            fastrsc.content.api.net.RSCPacketFilter filter = staff.getWorld().getServer().getPacketFilter();
            read(staff, () -> filter.heldForReach(mute, host), "the IP hold a staff command reaches", refused, held -> {
                long now = (mute ? filter.getIpMutes() : filter.getIpBans()).getOrDefault(host, 0L);
                answer.accept(outOfReach(staff, kind, SanctionReach.later(held, now), end));
            });
        });
    }

    /** Each world's sanction queue ({@link #inTurn}). */
    private static final java.util.Map<Object, Queue> QUEUES = java.util.Collections.synchronizedMap(new java.util.WeakHashMap<>());
    /** The turn whose command is running or finishing on this thread, which a sanction check it makes there is part of. */
    private static final ThreadLocal<Turn> RUNNING = new ThreadLocal<>();
    /**
     * How long a reach's read is waited for before the command is refused, so its turn always ends and a stalled store holds
     * the world's queued sanction commands no longer.
     */
    public static final java.time.Duration READ_LIMIT = java.time.Duration.ofSeconds(15);

    /** A world's sanction commands: the one in its turn, and those issued since, in the order issued. */
    private static final class Queue {
        Object current;
        final java.util.ArrayDeque<Runnable> waiting = new java.util.ArrayDeque<>();
    }

    /** One sanction command's turn: over once each of its checks has been answered or refused. */
    private static final class Turn {
        final Queue queue;
        int open;

        Turn(Queue queue) {
            this.queue = queue;
        }
    }

    /**
     * {@code command} as a sanction command in its turn: the world's sanction commands, every one a reach check or
     * {@link #inQueue} gives, take their turns one at a time in the order issued, so one that needs no read waits for one
     * before it that does, whatever its target, an account's or an IP host's. A check a command makes in its own turn (as
     * {@code ::muteall}'s of the related accounts) is part of that turn and never waits. The turn ends once every check
     * of it has run its {@code refuse} or {@code then}, a failure or a read past {@link #READ_LIMIT} refusing, and then
     * the next command waiting starts, as an event. Nothing waits on a command issued after it. In lockstep and test
     * mode every read is waited for where it is asked, so every turn ends before the next command is issued.
     * A deliberate deviation (design §2, D-sanction-reach).
     */
    private static <T> void inTurn(Player staff, java.util.function.Consumer<String> refuse, java.util.function.Consumer<T> then,
            java.util.function.BiConsumer<java.util.function.Consumer<String>, java.util.function.Consumer<T>> command) {
        Turn running = RUNNING.get();
        if (running != null) {
            within(staff, running, refuse, then, command);
            return;
        }
        Queue q = QUEUES.computeIfAbsent(staff.getWorld().engine(), w -> new Queue());
        Runnable start = () -> {
            Turn t = new Turn(q);
            q.current = t;
            within(staff, t, refuse, then, command);
        };
        if (q.current == null) {
            start.run();
        } else {
            q.waiting.add(start);
        }
    }

    /**
     * {@code command}, a sanction command needing no reach check ({@code ::banall}, {@code ::unbanall}), in its turn in the
     * world's sanction queue ({@link #inTurn}), a deliberate deviation (design §2, D-sanction-reach).
     */
    public static void inQueue(Player staff, Runnable command) {
        inTurn(staff, line -> {}, v -> {}, (refused, answered) -> {
            command.run();
            answered.accept(null);
        });
    }

    /** One check of turn {@code t}: open until it has run {@code refuse} or {@code then}, or thrown. */
    private static <T> void within(Player staff, Turn t, java.util.function.Consumer<String> refuse, java.util.function.Consumer<T> then,
            java.util.function.BiConsumer<java.util.function.Consumer<String>, java.util.function.Consumer<T>> command) {
        t.open++;
        boolean[] closed = {false};
        Runnable close = () -> {
            if (closed[0]) {
                return;
            }
            closed[0] = true;
            if (--t.open == 0) {
                next(staff, t.queue);
            }
        };
        java.util.function.Consumer<String> refused = line -> {
            if (closed[0]) {
                return;
            }
            Turn was = RUNNING.get();
            RUNNING.set(t);
            try {
                refuse.accept(line);
            } finally {
                RUNNING.set(was);
                close.run();
            }
        };
        java.util.function.Consumer<T> answered = v -> {
            if (closed[0]) {
                return;
            }
            Turn was = RUNNING.get();
            RUNNING.set(t);
            try {
                then.accept(v);
            } finally {
                RUNNING.set(was);
                close.run();
            }
        };
        Turn was = RUNNING.get();
        RUNNING.set(t);
        try {
            command.accept(refused, answered);
        } catch (RuntimeException | Error e) {
            close.run();
            throw e;
        } finally {
            RUNNING.set(was);
        }
    }

    /** The queue's turn over: the next command waiting started as an event, the queue held for it meanwhile. */
    private static void next(Player staff, Queue q) {
        Runnable start = q.waiting.poll();
        if (start == null) {
            q.current = null;
            return;
        }
        q.current = start;
        staff.getWorld().getServer().getGameEventHandler().add(new fastrsc.content.api.event.rsc.ImmediateEvent(staff.getWorld(), "Sanction turn") {
            @Override
            public void action() {
                start.run();
            }
        });
    }

    /**
     * A reach's read of the store, which the tick does not wait for live ({@link fastrsc.server.SqlLane#read}): {@code then}
     * with its value on the game thread, or a store that fails {@code refuse}d with {@link #UNREAD}, the command failing
     * closed. Waited for where the game thread waits for its work (lockstep, test mode), each run there and then; live,
     * each runs as an event at the next tick, as the SQL pool's work hands its answers back (PlayerModerator.java:119-273).
     * A deliberate deviation (design §2, D-sanction-reach): upstream reads no reach.
     */
    private static <T> void read(Player staff, java.util.function.Supplier<java.util.concurrent.CompletableFuture<T>> asked, String what,
            java.util.function.Consumer<String> refuse, java.util.function.Consumer<T> then) {
        java.util.concurrent.CompletableFuture<T> f;
        try {
            f = asked.get().orTimeout(READ_LIMIT.toMillis(), java.util.concurrent.TimeUnit.MILLISECONDS);
        } catch (RuntimeException e) {
            // A pool that refuses the read refuses the command.
            f = java.util.concurrent.CompletableFuture.failedFuture(e);
        }
        boolean[] asking = {true};
        staff.getWorld().engine().sql.read(f, what, (v, e) -> {
            Runnable rest = e != null ? () -> refuse.accept(UNREAD) : () -> then.accept(v);
            if (asking[0]) {
                rest.run();
                return;
            }
            staff.getWorld().getServer().getGameEventHandler().add(new fastrsc.content.api.event.rsc.ImmediateEvent(staff.getWorld(), "Sanction reach") {
                @Override
                public void action() {
                    rest.run();
                }
            });
        });
        asking[0] = false;
    }

    private static String lower(String name) {
        return name.toLowerCase(java.util.Locale.ROOT);
    }

    /**
     * Whether {@code staff} is shown a player's IP address in a command's answer: upstream shows it to a moderator in
     * {@code ::info} (Moderator.java:836-838) and to a super moderator in {@code ::ipcount}, {@code ::ipban}, {@code ::ipmute},
     * {@code ::viewipbans} and {@code ::viewipmutes} (SuperModerator.java:486-494, :590-592, :670-675, :682-694, :720), and to an
     * administrator alone in {@code ::check} (PlayerModerator.java:196). Here every one of them asks the deployment's
     * staff rules' one threshold for addresses and private messages, an administrator by default,
     * a deliberate deviation (design §2, D-staff-ips).
     */
    public static boolean seesIps(Player staff) {
        return staff.getWorld().engine().staffRules.allows(staff.getGroupID(), fastrsc.server.staff.StaffRules.Capability.SEE_PRIVATE);
    }

    /**
     * The rank test of the staff plugin {@code plugin}'s branch for {@code command} ({@code upstream}, the plugin's own):
     * the deployment's staff rules' capability for the same action on the website where the branch has one
     * ({@link fastrsc.server.staff.StaffCommands#reaches(fastrsc.server.staff.StaffRules, String, String, int, int, boolean)}),
     * whose defaults are upstream's split, a deliberate deviation (design §2, D-staff-rules-in-game).
     *
     * @param plugin the plugin's simple name
     */
    public static boolean reaches(Player staff, String plugin, String command, String[] args, boolean upstream) {
        return fastrsc.server.staff.StaffCommands.reaches(staff.getWorld().engine().staffRules, fastrsc.server.staff.StaffCommands.PLUGINS + plugin,
                command.toLowerCase(java.util.Locale.ROOT), args.length, staff.getGroupID(), upstream);
    }

    /**
     * The cache keys a mute is kept in (Player.java:1352-1374):
     * {@code ::setcache} and {@code ::deletecache} change them only for staff the rules give the mute capability, a deliberate deviation (design §2, D-staff-rules-in-game).
     */
    public static final java.util.Set<String> MUTE_KEYS = java.util.Set.of("mute_expires", "global_mute", "shadow_mute");

    /** Whether the deployment's staff rules give {@code staff} the capability {@code c}, a deliberate deviation (design §2, D-staff-rules-in-game). */
    public static boolean holds(Player staff, fastrsc.server.staff.StaffRules.Capability c) {
        return staff.getWorld().engine().staffRules.allows(staff.getGroupID(), c);
    }

    /**
     * Whether the deployment leaves the staff item {@code item}'s power on ({@code staff_item_<item>},
     * {@link fastrsc.server.staff.StaffCommands#ITEMS}); off, the staff member is answered as a player is, a deliberate deviation (design §2, D-staff-items).
     */
    public static boolean item(Player staff, String item) {
        return staff.getWorld().engine().staffSwitches.itemOn(item);
    }

    /**
     * A staff item's power used, written as a staff row and posted as a staff command is
     * ({@link fastrsc.server.staff.StaffAudit}), a deliberate deviation (design §2, D-staff-audit): upstream writes none.
     *
     * @param target the player it was used on, null for none
     * @param what what was done and to what, each a word of the row's arguments
     */
    public static void used(Player staff, String item, Player target, Object... what) {
        String[] args = new String[what.length];
        for (int i = 0; i < what.length; i++) {
            args[i] = String.valueOf(what[i]);
        }
        fastrsc.server.staff.StaffAudit.usedOn(staff.getWorld().engine(), staff.engine(), "item " + item,
                target == null ? null : target.getUsername(), args);
    }
}
