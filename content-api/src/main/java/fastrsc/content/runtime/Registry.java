package fastrsc.content.runtime;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.content.api.model.world.World;
import fastrsc.server.action.Content;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.event.PluginEvent;
import fastrsc.server.rng.Stream;
import fastrsc.server.staff.StaffAudit;
import fastrsc.server.staff.StaffCommands;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Plugin dispatch, upstream's {@code PluginHandler.handlePlugin} (PluginHandler.java:185-230) without
 * reflection: each trigger's plugins in the order upstream tries them, every block called in that
 * order, every plugin that blocks queued as its event, and the default handler only when none did.
 *
 * <p><b>The order.</b> Upstream keeps each trigger's plugins in a {@code HashMultimap} keyed by trigger
 * (PluginHandler.java:44), whose per-key {@code HashSet} iterates in the identity-hash order of the
 * instances. The reference draws each instance's hash once per boot from (plugin-order, world) instead
 * (rng-streams §5), in load order, the first default handler skipped (reference PluginHandler.java:76-133);
 * the engine draws the same values at boot and hands them over ({@link Content.Plugin}). Entries with
 * those hashes go into a {@code java.util.HashSet} per trigger in the same order, Guava's set for a
 * multimap key being a plain {@code HashSet} of initial capacity 3 (Guava 30.1.1 {@code HashMultimap}).
 * Iteration order is then the reference's exactly, bucket collisions and resizes included; it is taken
 * once, at boot, into an array per trigger.
 *
 * <p><b>Whose trigger.</b> A trigger is the registry's once every plugin class that implements it is
 * ported or native, and its default handler is ported. Until then the core's stand-in runs it
 * ({@link fastrsc.server.action.CoreTriggers}), which knows which targets a plugin would block.
 */
public final class Registry implements Triggers {

    /** The default handler: the first {@code DefaultHandler} in the jar (PluginHandler.java:76-90). */
    static final String DEFAULT = "com.openrsc.server.plugins.authentic.defaults.Default";
    private static final String UPSTREAM_PLUGINS = "com.openrsc.server.plugins.";
    private static final String PORTED_PLUGINS = "fastrsc.content.plugins.";

    /** A plugin as the registry holds it: hashed by its drawn value, equal only to itself. */
    static final class Entry {
        final String name;
        final String simpleName;
        final Object instance;
        final Content.Native nativePlugin;
        final int hash;

        Entry(String name, Object instance, Content.Native nativePlugin, int hash) {
            this.name = name;
            this.simpleName = name.substring(name.lastIndexOf('.') + 1);
            this.instance = instance;
            this.nativePlugin = nativePlugin;
            this.hash = hash;
        }

        boolean present() {
            return instance != null || nativePlugin != null;
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object o) {
            return o == this;
        }
    }

    private final Map<String, Entry[]> order = new HashMap<>();
    private final Map<Trigger, Dispatch> handled = new EnumMap<>(Trigger.class);
    private final Entry defaultHandler;
    private final World world;
    private final Triggers core;
    private final Failures failures;
    private final StaffCommands staffCommands;
    /** The plugin that runs each resumable crossing. */
    private final Map<fastrsc.content.api.content.ResumableCrossings.Crossing, Entry> resumers =
            new EnumMap<>(fastrsc.content.api.content.ResumableCrossings.Crossing.class);

    private Registry(World world, Entry defaultHandler, Triggers core, boolean flagFailures, StaffCommands staffCommands) {
        this.world = world;
        this.defaultHandler = defaultHandler;
        this.core = core;
        this.failures = new Failures(world, flagFailures);
        this.staffCommands = staffCommands;
    }

    /**
     * @param plugins the plugin instances in load order with their drawn hashes
     * @param natives the plugin classes the engine implements, by upstream class name
     * @param world the content API's world, through which the arguments are made
     * @param core what runs a trigger the registry does not take
     * @param flagFailures whether every block and plugin that throws is logged with its frames and counted
     *     ({@link Failures}): the test capability
     * @param staffCommands the staff commands the deployment turns off
     */
    public static Registry build(List<Content.Plugin> plugins, Map<String, Content.Native> natives, World world, Triggers core,
            boolean flagFailures, StaffCommands staffCommands) {
        return ordered(plugins, natives, world, core, flagFailures, staffCommands, MAKER.get());
    }

    /** The content module's {@link PluginMaker}, found on the class path the first time a registry is made. */
    static final java.util.function.Supplier<PluginMaker> MAKER = new java.util.function.Supplier<>() {
        private PluginMaker found;

        @Override
        public synchronized PluginMaker get() {
            if (found == null) {
                found = java.util.ServiceLoader.load(PluginMaker.class, PluginMaker.class.getClassLoader()).findFirst()
                        .orElseThrow(() -> new IllegalStateException("no plugin maker on the class path: the content module is missing"));
            }
            return found;
        }
    };

    /**
     * The registry's plugins made and put in their order. With a world, each class is loaded into it as it
     * is made, in load order, as upstream's loop does (PluginHandler.java:76-121).
     */
    static Registry ordered(List<Content.Plugin> plugins, Map<String, Content.Native> natives, World world, Triggers core,
            boolean flagFailures) {
        return ordered(plugins, natives, world, core, flagFailures, StaffCommands.ALL_ON, MAKER.get());
    }

    /** {@link #ordered}, its plugins made by {@code maker}. */
    static Registry ordered(List<Content.Plugin> plugins, Map<String, Content.Native> natives, World world, Triggers core,
            boolean flagFailures, PluginMaker maker) {
        return ordered(plugins, natives, world, core, flagFailures, StaffCommands.ALL_ON, maker);
    }

    static Registry ordered(List<Content.Plugin> plugins, Map<String, Content.Native> natives, World world, Triggers core,
            boolean flagFailures, StaffCommands staffCommands, PluginMaker maker) {
        Entry def = new Entry(DEFAULT, instantiate(DEFAULT, maker), null, 0);
        Registry r = new Registry(world, def, core, flagFailures, staffCommands);
        Map<String, Set<Entry>> sets = new HashMap<>();
        for (Content.Plugin p : plugins) {
            Content.Native n = natives.get(p.name());
            Entry e = new Entry(p.name(), n != null ? null : instantiate(p.name(), maker), n, p.hash());
            if (world != null) {
                register(world, e.instance);
            }
            for (String t : p.triggers()) {
                sets.computeIfAbsent(t, k -> new HashSet<>(3)).add(e);
            }
            if (e.instance instanceof fastrsc.content.api.content.ResumableCrossings.Resumer resumer) {
                for (fastrsc.content.api.content.ResumableCrossings.Crossing c : resumer.crossings()) {
                    Entry was = r.resumers.put(c, e);
                    if (was != null) {
                        throw new IllegalStateException(c + " is resumed by both " + was.name + " and " + e.name);
                    }
                }
            }
        }
        sets.forEach((t, set) -> r.order.put(t, set.toArray(new Entry[0])));
        if (def.instance != null) {
            for (Dispatch d : Dispatch.values()) {
                boolean all = true;
                for (Entry e : r.order.getOrDefault(d.trigger, new Entry[0])) {
                    all &= e.present();
                }
                if (all) {
                    r.handled.put(d.handles, d);
                }
            }
        }
        return r;
    }

    /**
     * PluginHandler.java:82-114: a minigame, then a quest, registered with the world, a registrar's
     * {@code init} run, then a shop plugin's shops added, as the plugins load.
     */
    private static void register(World world, Object instance) {
        if (instance instanceof fastrsc.content.api.plugins.MiniGameInterface m) {
            world.registerMiniGame(m);
        }
        if (instance instanceof fastrsc.content.api.plugins.QuestInterface q) {
            world.registerQuest(q);
        }
        if (instance instanceof fastrsc.content.api.plugins.AbstractRegistrar registrar) {
            registrar.init(world.getServer());
        }
        if (instance instanceof fastrsc.content.api.plugins.AbstractShop shopPlugin) {
            // PluginHandler.java:107-114: each shop into the world's list, then its ShopRestockEvent.
            for (fastrsc.content.api.model.Shop shop : shopPlugin.getShops(world)) {
                world.getShops().add(shop);
                world.engine().registerShop(shop.engine());
            }
        }
    }

    /**
     * The ported class of an upstream plugin, made as upstream makes it, through its no-argument constructor
     * (PluginHandler.java:100-112); null when not ported.
     */
    private static Object instantiate(String upstream, PluginMaker maker) {
        if (!upstream.startsWith(UPSTREAM_PLUGINS)) {
            return null;
        }
        return maker.make(PORTED_PLUGINS + upstream.substring(UPSTREAM_PLUGINS.length()));
    }

    /** The plugins a trigger tries, as made, in order; a native one left out. */
    public List<Object> plugins(String trigger) {
        List<Object> out = new ArrayList<>();
        for (Entry e : order.getOrDefault(trigger, new Entry[0])) {
            if (e.instance != null) {
                out.add(e.instance);
            }
        }
        return out;
    }

    /** The upstream class names a trigger tries, in order. */
    public List<String> order(String trigger) {
        List<String> out = new ArrayList<>();
        for (Entry e : order.getOrDefault(trigger, new Entry[0])) {
            out.add(e.name);
        }
        return out;
    }

    /** Per trigger the registry could run but does not, the plugin classes it waits for. */
    public Map<String, List<String>> missing() {
        Map<String, List<String>> out = new java.util.TreeMap<>();
        for (Dispatch d : Dispatch.values()) {
            if (handled.containsKey(d.handles)) {
                continue;
            }
            List<String> m = new ArrayList<>();
            if (defaultHandler.instance == null) {
                m.add(DEFAULT);
            }
            for (Entry e : order.getOrDefault(d.trigger, new Entry[0])) {
                if (!e.present()) {
                    m.add(e.name);
                }
            }
            out.put(d.trigger, m);
        }
        return out;
    }

    /** The content API's world, through which the arguments are made. */
    public World world() {
        return world;
    }

    /** The triggers the registry runs; the rest go to the core's stand-in. */
    public Set<Trigger> handled() {
        return handled.keySet();
    }

    @Override
    public boolean handle(Trigger trigger, fastrsc.server.model.player.Player owner, Object... data) {
        Dispatch d = handled.get(trigger);
        if (d == null) {
            return core.handle(trigger, owner, data);
        }
        Player player = world.player(owner);
        player.fromEngine();
        try {
            return dispatch(d, trigger, owner, player, data);
        } finally {
            player.toEngine();
        }
    }

    private boolean dispatch(Dispatch d, Trigger trigger, fastrsc.server.model.player.Player owner, Player player, Object[] data) {
        Object[] args = d.args(world, player, data);
        WalkToAction walkTo = d.passesWalkTo() ? owner.runningWalkToAction : null;
        ScriptEvent.Carried carried = new ScriptEvent.Carried(carriedNow(owner, d.carried(data)));
        boolean blocked = false;
        boolean silenced = false;
        String command = d == Dispatch.COMMAND ? (String) args[1] : null;
        List<Audit> audits = command != null ? new ArrayList<>() : null;
        for (Entry e : order.getOrDefault(d.trigger, new Entry[0])) {
            if (e.nativePlugin != null) {
                if (e.nativePlugin.block(trigger, owner, data)) {
                    blocked = true;
                    String name = e.simpleName + ".on" + d.name;
                    Script script = Script.ofEngine(name, stream(e, owner), new ScriptContext(world, player, d.entity), args,
                            s -> e.nativePlugin.run(trigger, owner, data));
                    queue(owner, player, script, walkTo, carried);
                }
                continue;
            }
            boolean block;
            try {
                block = d.block(e.instance, args);
            } catch (RuntimeException | Error ex) {
                if (ex instanceof UnsupportedOperationException u) {
                    world.engine().notBuilt.contain(u, fastrsc.server.NotBuilt.who(owner), "the block " + e.name + "." + d.name);
                }
                // Logged, and not blocking (PluginHandler.java:214-216): an Error too, which Method.invoke hands over as an
                // InvocationTargetException (:209).
                failures.block(d.trigger, e.name, ex);
                block = false;
            }
            if (block) {
                blocked = true;
                String key = command != null ? StaffCommands.keyOf(e.name, command) : null;
                String off = command != null ? staffCommands.off(e.name, command) : null;
                if (off != null) {
                    if (!silenced) {
                        world.log("staff command ::" + command + " of " + owner.username + ": off");
                        silenced = true;
                    }
                    boolean queued = silence(e, d, owner, player, args, walkTo, carried);
                    audits.add(new Audit(e, key, null, queued ? StaffAudit.OFF : StaffAudit.OFF + ", " + REFUSED));
                } else if (command != null && UnsupportedCommands.refuses(e.simpleName, command)) {
                    boolean queued = refuse(e, d, owner, player, command, walkTo, carried);
                    audits.add(new Audit(e, key, null, queued ? StaffAudit.UNSUPPORTED : StaffAudit.UNSUPPORTED + ", " + REFUSED));
                } else {
                    Script script = invoke(e, d, owner, player, args, walkTo, carried);
                    if (key != null) {
                        audits.add(new Audit(e, key, script, script == null ? REFUSED : null));
                    }
                }
            }
        }
        if (audits != null) {
            audit(audits, owner, command, (String[]) args[2]);
        }
        if (!blocked) {
            // For a trigger that names an item the default only says nothing happens, or opens a door for its key,
            // making no item (Default.java:37-194, DoorAction.java:1097-1098), so it runs whatever the items have become.
            invoke(defaultHandler, d, owner, player, args, walkTo, new ScriptEvent.Carried(new fastrsc.server.model.player.Item[0]));
        }
        return blocked;
    }

    /**
     * Those of the trigger's items the owner carries as it dispatches. An option asked for several of an item names a copy
     * at that amount (ItemActionHandler.java:61), which no container holds and the plugins look up by its id.
     */
    private static fastrsc.server.model.player.Item[] carriedNow(fastrsc.server.model.player.Player owner,
            fastrsc.server.model.player.Item[] items) {
        return java.util.Arrays.stream(items).filter(i -> ScriptEvent.carries(owner, i)).toArray(fastrsc.server.model.player.Item[]::new);
    }

    /** A result of a plugin's event the store would not take: one of its name stands (EventStore.add). */
    private static final String REFUSED = "refused: an event of its name stands";

    /**
     * A blocking plugin whose branch takes a staff command: its key, its script when it runs one, and its result when it is
     * known at dispatch.
     */
    private record Audit(Entry entry, String key, Script script, String result) {}

    /**
     * The staff row of a staff command, a deliberate deviation (design §2, D-staff-audit): one for the command, by the plugin
     * whose branch is the command's own (its key's first in {@link StaffCommands#BRANCHES}, so Moderator's {@code ::bank}
     * rather than the Event plugin's branch for one account), else the first that took it; at dispatch for a command turned
     * off, unsupported or refused, else once its script has ended, with what it answered the staff member with as it ran.
     */
    private void audit(List<Audit> audits, fastrsc.server.model.player.Player owner, String command, String[] args) {
        Audit a = null;
        for (Audit x : audits) {
            if (x.key() != null && StaffCommands.home(x.key()).equals(x.entry().name)) {
                a = x;
                break;
            }
            if (a == null && x.key() != null) {
                a = x;
            }
        }
        if (a == null) {
            return;
        }
        if (a.result() != null) {
            StaffAudit.used(world.engine(), owner, "::" + command, args, a.result(), "");
            return;
        }
        Script script = a.script();
        StringBuilder answer = new StringBuilder();
        script.whenStarted(() -> owner.staffAnswer = answer);
        script.whenEnded(() -> {
            if (owner.staffAnswer == answer) {
                owner.staffAnswer = null;
            }
            Throwable failure = script.failure();
            String result = failure != null ? "failed: " + failure.getClass().getSimpleName()
                    : script.finished() ? StaffAudit.RAN : "stopped";
            StaffAudit.used(world.engine(), owner, "::" + command, args, result, answer.toString());
        });
    }

    /**
     * At a login, the crossing the player's cache records it was saved part-way through, run on from the recorded step as
     * the plugin's event, queued as any plugin's, which first runs in the player's event pass. The player is busy from the
     * login on, so a walk its client sends before that pass is refused as one sent during the crossing is
     * (WalkRequest.java:24-29). A record that names no crossing a plugin here resumes, or a step or place its crossing
     * cannot take, is logged and cleared, and nothing runs; one whose crossing fails to start or throws is logged and
     * cleared too. A deliberate deviation (design §2, D-resumable-crossings).
     */
    public void resumeCrossing(fastrsc.server.model.player.Player owner) {
        Object record = owner.cache.get(fastrsc.content.api.content.ResumableCrossings.KEY);
        if (record == null) {
            return;
        }
        try {
            start(owner, record);
        } catch (RuntimeException ex) {
            owner.cache.remove(fastrsc.content.api.content.ResumableCrossings.KEY);
            world.log("crossing: " + owner.username + "'s record " + record + " could not start: cleared");
            failures.plugin("onResumeCrossing", ex);
        }
    }

    /** The crossing {@code record} names, queued for {@code owner}; a record that names none cleared. */
    private void start(fastrsc.server.model.player.Player owner, Object record) {
        fastrsc.content.api.content.ResumableCrossings.Saved saved = fastrsc.content.api.content.ResumableCrossings.parse(record);
        Entry e = saved == null ? null : resumers.get(saved.crossing());
        if (e == null) {
            world.log("crossing: " + owner.username + "'s record " + record + " resumes nothing: cleared");
            owner.cache.remove(fastrsc.content.api.content.ResumableCrossings.KEY);
            return;
        }
        Player player = world.player(owner);
        player.fromEngine();
        try {
            String name = e.simpleName + ".onResumeCrossing";
            fastrsc.content.api.content.ResumableCrossings.Resumer resumer = (fastrsc.content.api.content.ResumableCrossings.Resumer) e.instance;
            Script script = new Script(name, stream(e, owner), new ScriptContext(world, player, ScriptContext.EntityType.NONE),
                    new Object[] {player}, s -> {
                try {
                    resumer.resume(s, player, saved.crossing(), saved.step(), saved.place());
                } catch (Script.End ex) {
                    throw ex;
                } catch (RuntimeException | Error ex) {
                    // A record whose run throws would throw again at every login.
                    owner.cache.remove(fastrsc.content.api.content.ResumableCrossings.KEY);
                    world.log("crossing: " + owner.username + "'s record " + record + " threw: cleared");
                    if (!(ex instanceof UnsupportedOperationException)) {
                        failures.plugin(name, ex);
                    }
                    throw ex;
                }
            });
            if (queue(owner, player, script, null, new ScriptEvent.Carried(new fastrsc.server.model.player.Item[0]))) {
                owner.busy = true;
            }
        } finally {
            player.toEngine();
        }
    }

    /** {@code PluginHandler.invokePluginAction} (PluginHandler.java:232-305): the plugin's task and its event; null when the store refused it. */
    private Script invoke(Entry e, Dispatch d, fastrsc.server.model.player.Player owner, Player player, Object[] args, WalkToAction walkTo,
            ScriptEvent.Carried carried) {
        String name = e.simpleName + ".on" + d.name;
        Script script = new Script(name, stream(e, owner), new ScriptContext(world, player, d.entity), args, s -> {
            try {
                d.on(e.instance, s, args);
            } catch (Script.End | UnsupportedOperationException ex) {
                throw ex;
            } catch (RuntimeException | Error ex) {
                failures.plugin(name, ex);
                throw ex;
            }
        });
        return queue(owner, player, script, walkTo, carried) ? script : null;
    }

    /** An unsupported command, answered where its plugin's task would have run ({@link UnsupportedCommands}). */
    private boolean refuse(Entry e, Dispatch d, fastrsc.server.model.player.Player owner, Player player, String command, WalkToAction walkTo,
            ScriptEvent.Carried carried) {
        Script script = new Script(e.simpleName + ".on" + d.name, stream(e, owner), new ScriptContext(world, player, d.entity),
                new Object[] {player, command, new String[0]}, s -> {
            player.message(UnsupportedCommands.REPLY);
            world.log("unsupported command ::" + command + " of player " + owner.username + ": refused");
        });
        return queue(owner, player, script, walkTo, carried);
    }

    /**
     * A staff command the deployment turns off, a deliberate deviation (design §2, D-staff-commands): its plugin's task is
     * queued as for a command the plugin has no branch for, which runs {@code onCommand} through a chain that matches nothing
     * and sends nothing (CommandHandler.java:126-130), so the player is answered as for an unknown command.
     */
    private boolean silence(Entry e, Dispatch d, fastrsc.server.model.player.Player owner, Player player, Object[] args, WalkToAction walkTo,
            ScriptEvent.Carried carried) {
        Script script = new Script(e.simpleName + ".on" + d.name, stream(e, owner), new ScriptContext(world, player, d.entity), args, s -> {});
        return queue(owner, player, script, walkTo, carried);
    }

    /**
     * PluginHandler.java:276-291: the plugin's event queued. A player who walked away from a menu and asks
     * again while an event of that name stands has the first plugin talking to an NPC stopped and taken
     * out first. Whether the store took the event: it takes none while one of its name and owner stands.
     */
    private boolean queue(fastrsc.server.model.player.Player owner, Player player, Script script, WalkToAction walkTo,
            ScriptEvent.Carried carried) {
        PluginEvent event = new PluginEvent(owner, script.name(), new ScriptEvent(owner, walkTo, carried, script));
        script.pluginEvent(event);
        if (owner.canceledMenuHandler && world.engine().events.contains(event)) {
            owner.canceledMenuHandler = false;
            for (Script s : player.getOwnedPlugins()) {
                if (s.getScriptContext().getInteractingNpc() != null) {
                    s.pluginEvent().stop();
                    world.engine().events.remove(s.pluginEvent());
                    break;
                }
            }
        }
        return world.engine().events.add(event);
    }

    /** The dispatch stream: {@code plugin:<class after the plugin root>}, owned by the player (rng-streams §4). */
    private Stream stream(Entry e, fastrsc.server.model.player.Player owner) {
        return world.engine().streams.stream("plugin:" + e.name.substring(UPSTREAM_PLUGINS.length()), owner.usernameHash);
    }
}
