package fastrsc.server;

import fastrsc.server.persist.ClanTables;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.List;
import java.util.ServiceLoader;
import java.util.function.LongFunction;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

/**
 * What a world boots on besides its data root: where its characters persist, and how its socials reach the rest of
 * the deployment (design §8). {@link #onItsOwn} is a world on its own, upstream's scope: its own Postgres database and
 * its own socials. A deployment's host gives each of its worlds the deployment's store and backbone.
 */
public interface WorldHost {

    /** Whether the host makes the store: a world on one names no {@code store_host} of its own. */
    boolean hostsStore();

    /** The world's store, made once its config is read; {@code now} is the world's wall clock in ms, {@code wallTime()}. */
    WorldStore store(ServerConfig config, Settings settings, Path dataRoot, LongSupplier now);

    /**
     * The world's socials.
     *
     * @param accounts every account the store lists at boot
     * @param local this world's player with a hash, null for none ({@code World.getPlayer(long)})
     * @param players this world's players in world-list order
     * @param receiver what applies a notice to this world's players
     */
    Backbone backbone(List<Backbone.Account> accounts, LongFunction<Peer> local, Supplier<List<Peer>> players,
            Notice.Receiver receiver);

    /**
     * The record of the world's own clans, which a world on its own keeps as upstream's {@code ClanManager} keeps its
     * database; null for a world whose clans are its backbone's, or kept in memory only.
     */
    default ClanTables clanTables() {
        return null;
    }

    /**
     * Whether this world may no longer write: another boot holds its number, or it was declared down while it could not
     * reach the deployment. The world then stops without saving anyone. Read between ticks.
     */
    default boolean fenced() {
        return false;
    }

    /**
     * The players logged in from each host, as {@code max_players_per_ip} counts them against its limit
     * (LoginRequest.java:248-252, IP_IN_USE, 6): upstream counts one server's, which a world on its own keeps; a
     * deployment's host counts its realm's worlds (docs/backbone.md).
     */
    interface PlayersPerIp {
        /** This world's players from {@code host} changed by {@code delta}. Its game thread. */
        void changed(String host, int delta);

        /** The players from {@code host} the limit counts. Its game thread. */
        int count(String host);

        /** The world has stopped: its players no longer count. */
        void close();
    }

    /**
     * The count the world's {@code max_players_per_ip} of {@code limit} reads; {@code own} is the world's own count.
     *
     * @throws IllegalArgumentException when the world's limit is not its realm's
     */
    default PlayersPerIp playersPerIp(int limit, java.util.function.ToIntFunction<String> own) {
        return new PlayersPerIp() {
            @Override
            public void changed(String host, int delta) {}

            @Override
            public int count(String host) {
                return own.applyAsInt(host);
            }

            @Override
            public void close() {}
        };
    }

    /**
     * The deployment's IP bans and mutes, which every world of it reads and writes
     * ({@code PacketFilter.Shared}); null for a world on its own, which keeps upstream's
     * {@code ipbans.txt} and {@code ipmutes.txt} in its data root (RSCPacketFilter.java:94-140). A deployment's host takes
     * the lines of those files in {@code dataRoot} into its list once, saying so to {@code log}, and leaves the files as
     * they are.
     */
    default fastrsc.server.persist.IpSanctionList ipSanctions(Path dataRoot, java.util.function.Consumer<String> log) {
        return null;
    }

    /**
     * The deployment's chat filter lists, which every world of it reads and writes ({@code WordFilter.Shared}); null for
     * a world on its own, which keeps upstream's {@code badwords.txt}, {@code goodwords.txt} and {@code alertwords.txt}
     * in its data root (MessageFilter.java:27-102). A deployment's host takes the words of those files in
     * {@code dataRoot} into its lists once, saying so to {@code log}, and leaves the files as they are.
     */
    default fastrsc.server.persist.WordListStore wordLists(Path dataRoot, java.util.function.Consumer<String> log) {
        return null;
    }

    /** The world's number, as its metrics name it: a deployment's own, else the conf's {@code world_number}. */
    default int worldNumber(int configured) {
        return configured;
    }

    /** The realm whose rules the world runs, as its metrics name it. */
    default String realm() {
        return "world";
    }

    /**
     * The bot transports the host's worlds share, one a realm, so a JVM's worlds of a realm are served by one link
     * (docs/launcher-tunnel.md §6); null for a world that serves its own.
     */
    default fastrsc.server.net.BotTransport.Shared botTransports() {
        return null;
    }

    /**
     * The hosted engine's hubs the host's worlds share, one a realm, so one link reaches every world of the JVM's realm
     * (docs/hosted-engine.md); null for a world that has its own. A deliberate deviation (design §2, D-hosted-engine).
     */
    default fastrsc.server.net.EngineLinks.Shared engineLinks() {
        return null;
    }

    /**
     * The world's hosted engine hub, attached to: the host's own hosted bots ({@code hosted_bots}) handed to it from its
     * first link on, if it keeps any (docs/hosted-engine.md §12). A deliberate deviation (design §2, D-hosted-engine).
     */
    default void engineHub(fastrsc.server.net.EngineLinks links, java.util.function.Consumer<String> log) {}

    /**
     * What watches the realm's hosted bots ({@code hosted_bots}) for their owners' pages on the JVM's map links
     * (docs/hosted-engine.md §13), made once a realm and closed with its links; null for a host that keeps none.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    default fastrsc.server.net.MapLinks.Owners hostedOwners(java.util.function.Consumer<String> log) {
        return null;
    }

    /**
     * The name of the JVM's WebSocket endpoint that serves this world's links ({@code fastrsc_websocket_name}), published
     * where the website's world list reads it, so clients find the link of the JVM serving each world. A world on its own
     * publishes nothing.
     */
    default void linkEndpoint(String name) {}

    /** What the world runs on: a server's sockets, files and AWT, unless the host has none of them. */
    default Platform platform() {
        return Platform.jvm();
    }

    /** Lets go of what the host opened for the world, once the world has stopped and its store is closed. */
    default void close() {}

    /** Makes the host of a world on its own: the backbone module's, found on the class path ({@link ServiceLoader}). */
    interface OnItsOwn {
        WorldHost host();
    }

    /**
     * A new host for one world on its own: its store in the Postgres database its settings name, its clans in
     * the same database, and its socials its own.
     */
    static WorldHost onItsOwn() {
        return ServiceLoader.load(OnItsOwn.class, OnItsOwn.class.getClassLoader()).findFirst()
                .orElseThrow(() -> new IllegalStateException("a world on its own keeps its characters in Postgres, through the"
                        + " backbone module, which is not on the class path"))
                .host();
    }
}
