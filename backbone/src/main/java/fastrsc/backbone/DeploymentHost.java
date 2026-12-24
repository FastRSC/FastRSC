package fastrsc.backbone;

import fastrsc.backbone.social.SharedBackbone;
import fastrsc.backbone.store.IpSanctions;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.backbone.store.WordLists;
import fastrsc.server.Settings;
import fastrsc.server.WorldHost;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.List;
import java.util.function.LongFunction;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

/**
 * A world of a deployment (design §8): its characters in the deployment's Postgres ({@link PgCharacterStore}), its
 * socials across every world ({@link SharedBackbone}), and its fencing, all through its {@link WorldNode}.
 */
public final class DeploymentHost implements WorldHost {


    private final WorldNode node;
    private final int lanes;
    private final boolean lazyAutosaves;
    private PgCharacterStore store;
    private SharedBackbone backbone;
    private IpSanctions ipSanctions;
    private WordLists wordLists;
    /** The world conf's {@code want_clans}: a world that has clans follows the deployment's. */
    private boolean clans;
    /** The JVM's bot transports, which its worlds share; null for the world's own. */
    private fastrsc.server.net.BotTransport.Shared botTransports;
    /** The JVM's hosted engine hubs, which its worlds share; null for the world's own. */
    private fastrsc.server.net.EngineLinks.Shared engineLinks;

    /**
     * @param lanes how many of the world's transactions of writes run at once
     * @param lazyAutosaves whether a transaction of autosaves alone commits without waiting for the log's flush
     */
    public DeploymentHost(WorldNode node, int lanes, boolean lazyAutosaves) {
        this.node = node;
        this.lanes = lanes;
        this.lazyAutosaves = lazyAutosaves;
    }

    public WorldNode node() {
        return node;
    }

    /** The bot transports the JVM's worlds share (docs/launcher-tunnel.md §6), set before the world boots. */
    public DeploymentHost botTransports(fastrsc.server.net.BotTransport.Shared shared) {
        this.botTransports = shared;
        return this;
    }

    @Override
    public fastrsc.server.net.BotTransport.Shared botTransports() {
        return botTransports;
    }

    /** The hosted engine's hubs the JVM's worlds share (docs/hosted-engine.md), set before the world boots. */
    public DeploymentHost engineLinks(fastrsc.server.net.EngineLinks.Shared shared) {
        this.engineLinks = shared;
        return this;
    }

    @Override
    public fastrsc.server.net.EngineLinks.Shared engineLinks() {
        return engineLinks;
    }

    @Override
    public void engineHub(fastrsc.server.net.EngineLinks links, java.util.function.Consumer<String> log) {
        links.wantedBy(() -> HostedDesired.start(node.db(), node.realmId(), links, log));
    }

    @Override
    public fastrsc.server.net.MapLinks.Owners hostedOwners(java.util.function.Consumer<String> log) {
        return HostedOwners.start(node.db(), node.realmId(), log);
    }

    /** The world's backbone, once it has booted: a host stepping worlds in lockstep flushes and catches it up. */
    public SharedBackbone backbone() {
        return backbone;
    }

    @Override
    public boolean hostsStore() {
        return true;
    }

    /**
     * The store, which writes the realm's new character as a registration here makes it (every skill at its minimum,
     * hits at 4,000) and makes it for every account without one here, before any login.
     */
    @Override
    public WorldStore store(ServerConfig config, Settings settings, Path dataRoot, LongSupplier now) {
        clans = config.custom().wantClans();
        store = new PgCharacterStore(node, defaults(config), lanes);
        store.lazyAutosaves(lazyAutosaves);
        node.wallClock(now);
        return store;
    }

    /**
     * The character a registration on {@code config}'s world makes, on the tile its first login lands on (as
     * {@code GameServer.firstLogin} puts it: tutorial island, or where players respawn with arrive_lumbridge,
     * LoginPacketHandler.java:95-100), where the site shows it until then.
     */
    static PgCharacterStore.RealmDefaults defaults(ServerConfig config) {
        SkillTable skills = SkillTable.of(config);
        boolean lumbridge = config.retro().arriveLumbridge();
        return new PgCharacterStore.RealmDefaults(lumbridge ? config.custom().respawnLocationX() : 216,
                lumbridge ? config.custom().respawnLocationY() : 744, skills.minLevels().clone(), skills.newXp());
    }

    @Override
    public Backbone backbone(List<Backbone.Account> accounts, LongFunction<Peer> local, Supplier<List<Peer>> players,
            Notice.Receiver receiver) {
        // The engine marks every change to its players' socials (GameWorld.socialsChanged).
        backbone = new SharedBackbone(node, accounts, local, players, store::epochOf, clans, true);
        store.onEpochMoved(backbone::epochMoved);
        backbone.receiver(receiver);
        return backbone;
    }

    @Override
    public void linkEndpoint(String name) {
        node.deployment().link(node.number(), node.instance(), name);
    }

    @Override
    public boolean fenced() {
        return node.fenced();
    }

    @Override
    public String realm() {
        return node.realm();
    }

    @Override
    public int worldNumber(int configured) {
        return node.number();
    }

    /**
     * The deployment's IP bans and mutes, with the data root's {@code ipbans.txt} and {@code ipmutes.txt} taken into
     * them once ({@link IpSanctions#importFiles}).
     */
    @Override
    public synchronized fastrsc.server.persist.IpSanctionList ipSanctions(Path dataRoot, java.util.function.Consumer<String> log) {
        if (ipSanctions == null) {
            ipSanctions = new IpSanctions(node.db(), node.endpoint(), node.number());
        }
        ipSanctions.importFiles(dataRoot, log);
        return ipSanctions;
    }

    /**
     * The deployment's chat filter lists, with the data root's {@code badwords.txt}, {@code goodwords.txt} and
     * {@code alertwords.txt} taken into them once ({@link WordLists#importFiles}).
     */
    @Override
    public synchronized fastrsc.server.persist.WordListStore wordLists(Path dataRoot, java.util.function.Consumer<String> log) {
        if (wordLists == null) {
            wordLists = new WordLists(node.db(), node.endpoint(), node.number());
        }
        wordLists.importFiles(dataRoot, log);
        return wordLists;
    }

    @Override
    public synchronized void close() {
        if (ipSanctions != null) {
            ipSanctions.close();
        }
        if (wordLists != null) {
            wordLists.close();
        }
    }

    /** The realm's count across its worlds in this JVM ({@code max_players_per_ip} is per realm, docs/backbone.md). */
    @Override
    public PlayersPerIp playersPerIp(int limit, java.util.function.ToIntFunction<String> own) {
        return node.deployment().playersPerIp(node.realm()).join(limit);
    }
}
