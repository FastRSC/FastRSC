package fastrsc.server.persist;

import fastrsc.server.CheckResult;
import fastrsc.server.social.StaffOrder;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;

/**
 * A deployment's IP bans and mutes in its store: what upstream's one world keeps in its memory and in {@code ipbans.txt}
 * and {@code ipmutes.txt} (RSCPacketFilter.java:94-140); the deviation is {@code PacketFilter.Shared}'s.
 */
public interface IpSanctionList {

    /**
     * What a booting world takes for one kind.
     *
     * @param held each host banned, or muted, on every world: -1 for good, else its end in wall ms; none ended by the
     *     time asked about
     * @param list the hosts kept for good, upstream's file, which a reload puts back
     * @param version the kind's version these are as of: the world applies only the kind's changes after it
     */
    record Held(Map<String, Long> held, List<String> list, long version) {}

    /** The bans ({@code mute} false) or mutes as a booting world takes them at wall time {@code now}. Blocks. */
    Held held(boolean mute, long now);

    /**
     * How the store holds {@code host}'s ban ({@code mute} false) or mute: -1 for good, 0 for none, else its end in wall
     * ms. A staff command's reach test reads it ({@link fastrsc.server.staff.SanctionReach}), so a hold made on another
     * world or the website counts before this world is told of it, a deliberate deviation (design §2, D-sanction-reach).
     * Off the calling thread.
     */
    java.util.concurrent.CompletableFuture<Long> stored(boolean mute, String host);

    /**
     * A ban or mute made, lifted or made for good on a world, as {@code o} carries it: the host's hold set, for good or
     * until {@code o.until()}, or dropped, and the list changed as {@code o.list()} says, a hold for good listed whatever it
     * says (the order sent then says so); and the change, with the kind's
     * version it took, sent to every world, this one among them, as it commits. Off the calling thread; done once the
     * store has it. Changes are made, and their futures done, in the order asked for.
     */
    @CheckResult
    CompletableFuture<Void> change(StaffOrder.IpSanctioned o);

    /**
     * {@code clearAllIpBans} or {@code clearAllIpMutes} on a world: nothing of the kind held, and every world told as for
     * {@link #change}. In order with the changes.
     */
    @CheckResult
    CompletableFuture<Void> cleared(boolean mute);

    /**
     * {@code reloadIpBans} or {@code reloadIpMutes} on a world: the kind's list held for good, and nothing else for good,
     * the timed holds kept (D-sanction-reach), every world told as for {@link #change}.
     */
    @CheckResult
    CompletableFuture<Void> reloaded(boolean mute);
}
