package fastrsc.tools.stockui;

import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.Callable;

/**
 * Golden walks for the page's port of the client (web/frontend's {@code world/play/walk.test.ts}): each scene of {@code
 * walk-cases.txt} played into a fresh Client_Base {@code mudclient} (a {@link Minimap.Client}) as its own packets,
 * which its own {@code PacketHandler} reads, and its own frames ({@code handleGameInput}, which moves the players and
 * NPCs between ticks), and each of its walks sent by the client's own {@code walkTo…} methods, whose packet is read back
 * from its own write buffer.
 *
 * <p>Each packet is followed by a frame, as the client reads one packet a frame (checkConnection, mudclient.java:
 * 1655-1657) before it moves its mobs (:11896-12104). A scene's lines:
 *
 * <ul>
 *   <li>{@code scene <name> <landscape> <x> <z>}: the world's area packet (25) for the floor, then the players' (191)
 *       with the character at the tile;
 *   <li>{@code obj x z id dir …}, {@code wall x z id dir …}: one scenery packet (48), one boundaries packet (91), with
 *       an entry for each four numbers; {@code clear x z …}: one location clear packet (211);
 *   <li>{@code move x z}: the area packet when the floor changes, then the players' packet with the character there,
 *       the players it holds kept;
 *   <li>{@code npc index x z id}, {@code npcstep index dir}, {@code npcgone index}: one NPCs' packet (79), the NPCs it
 *       holds kept but the one named; {@code player index x z}, {@code playerstep index dir}, {@code playergone index}:
 *       one players' packet, likewise;
 *   <li>{@code frames n}: n frames; {@code death}: the death packet (83); {@code appearance}: the appearance screen's
 *       packet (59), and {@code appearance-closed} the screen closed as its accept button closes it (:11824);
 *   <li>{@code walk tile|minimap|item x z}, {@code walk object x z id dir}, {@code walk boundary x z id dir}, {@code walk
 *       mob npc|player index}: the walk the client's menu action sends. A mob's walk heads for its tile as the action
 *       reads it, {@code (currentX - 64) / tileSize} (:13467-13469). The client draws no world, so takes no click on
 *       it, while it is at its login screen, dead, between the death and the next region, or in a screen of its own
 *       (drawGame, :4985-5045): no walk.
 * </ul>
 *
 * <p>{@code walks.json} has, for each scene, the character's first tile, its steps in order (each packet's opcode and payload as the client read
 * it, the frames, the screen closed, each walk's target and packet or null), then the region's base, the client's
 * collision flags at the end ({@code [x × 96 + z]}, base64) and whether it has closed its connection.
 */
final class Walks {

    private static final int OFFSET_X = Minimap.OFFSET_X;
    private static final int OFFSET_Z = Minimap.OFFSET_Z;
    private static final int FLOOR_HEIGHT = Minimap.FLOOR_HEIGHT;

    private Walks() {}

    /** A scene: its landscape, the character's tile, then its lines in order. */
    record Scene(String name, Minimap.Landscape landscape, int x, int z, List<String[]> lines) {}

    static List<Scene> scenes() throws IOException {
        List<Scene> scenes = new ArrayList<>();
        try (InputStream in = Walks.class.getResourceAsStream("walk-cases.txt")) {
            if (in == null) {
                throw new IOException("no walk-cases.txt");
            }
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String line; (line = r.readLine()) != null;) {
                String[] w = line.trim().split("\\s+");
                if (w[0].isEmpty() || w[0].startsWith("#")) {
                    continue;
                }
                if (w[0].equals("scene")) {
                    scenes.add(new Scene(w[1], Minimap.Landscape.valueOf(w[2].toUpperCase(Locale.ROOT)),
                            Integer.parseInt(w[3]), Integer.parseInt(w[4]), new ArrayList<>()));
                } else {
                    scenes.getLast().lines().add(w);
                }
            }
        }
        return scenes;
    }

    /** Plays {@code s} into a client {@code fresh} makes, and sends its walks: the scene's JSON. */
    static String play(Callable<Minimap.Client> fresh, Scene s) throws Exception {
        try (Minimap.Client c = fresh.call()) {
            Player p = new Player(c);
            p.area(s.z() / FLOOR_HEIGHT);
            p.coords(s.x(), s.z(), -1, 0, 0, -1);
            for (String[] w : s.lines()) {
                try {
                    p.line(w);
                } catch (RuntimeException e) {
                    throw new IllegalStateException(s.name() + ": " + String.join(" ", w), e);
                }
            }
            return "{\"name\":\"" + s.name() + "\",\"landscape\":\"" + s.landscape().key() + "\",\"self\":[" + s.x()
                    + "," + s.z() + "],\"steps\":[\n"
                    + String.join(",\n", p.steps) + "\n],\"base\":[" + Minimap.get(c.mudclient, "midRegionBaseX") + ","
                    + Minimap.get(c.mudclient, "midRegionBaseZ") + "],\"collision\":\"" + p.collision()
                    + "\",\"closed\":" + p.closed() + "}";
        }
    }

    private static int n(String s) {
        return Integer.parseInt(s);
    }

    private static String json(String[] w, int from) {
        StringBuilder b = new StringBuilder("[\"").append(w[from]).append('"');
        for (int i = from + 1; i < w.length; i++) {
            b.append(',').append(w[i].matches("-?\\d+") ? w[i] : "\"" + w[i] + "\"");
        }
        return b.append(']').toString();
    }

    /** A packet's bits, as the client's getBitMask reads them: high bit first. */
    private static final class Bits {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        int current;
        int used;

        Bits put(int width, int v) {
            for (int i = width - 1; i >= 0; i--) {
                current = current << 1 | (v >> i & 1);
                if (++used == 8) {
                    out.write(current);
                    current = 0;
                    used = 0;
                }
            }
            return this;
        }

        byte[] bytes() {
            if (used > 0) {
                out.write(current << (8 - used));
                current = 0;
                used = 0;
            }
            return out.toByteArray();
        }
    }

    /** The client of one scene: its packet handler, its read and write buffers, and the steps played. */
    private static final class Player {
        final Minimap.Client c;
        final Object mc;
        final Object world;
        final Object handler;
        final Object stream;
        final Object incoming;
        final Object outgoing;
        final Object gameMode;
        final List<String> steps = new ArrayList<>();
        int selfX;
        int selfZ;
        int plane = -1;

        Player(Minimap.Client c) throws Exception {
            this.c = c;
            mc = c.mudclient;
            world = c.world;
            ClassLoader l = c.loader;
            // The models scenery is drawn with and the fonts the region's loading message is written in.
            call(mc, "loadModels", new Class<?>[0]);
            call(mc, "loadLogo", new Class<?>[0]);
            // The appearance screen's controls, which its frames read (mudclient.java:17773), without the login
            // screen's backdrop its guard's other values draw (:2089-2091).
            call(mc, "createAppearancePanel", new Class<?>[] {int.class, int.class}, -24595, 0);
            Class<?> handlerClass = l.loadClass("orsc.PacketHandler");
            handler = handlerClass.getConstructor(l.loadClass("orsc.mudclient")).newInstance(mc);
            Minimap.set(mc, "packetHandler", handler);
            stream = socketWithoutSocket(l);
            handlerClass.getMethod("setClientStream", stream.getClass()).invoke(handler, stream);
            incoming = Minimap.get(handler, "packetsIncoming");
            outgoing = Minimap.get(stream, "bufferBits");
            Minimap.set(mc, "party", l.loadClass("com.openrsc.interfaces.misc.party.Party")
                    .getConstructor(l.loadClass("orsc.mudclient")).newInstance(mc));
            // handleGameInput past its mob loops reads the panels the bake does not build, but not while the client
            // sleeps (mudclient.java:12197, :12491-12525); the sleep screen changes nothing a walk reads.
            Minimap.set(mc, "isSleeping", true);
            Class<?> modes = l.loadClass("orsc.enumerations.GameMode");
            gameMode = modes.getField("GAME").get(null);
            Minimap.set(mc, "currentViewMode", gameMode);
        }

        /**
         * A {@code Network_Socket} built by its superclass's constructor alone, which makes the write buffer the walks
         * are read from; its own would open a socket and a thread. Closed, it reads and sends nothing.
         */
        private static Object socketWithoutSocket(ClassLoader l) throws Exception {
            Class<?> socket = l.loadClass("orsc.net.Network_Socket");
            Constructor<?> base = l.loadClass("orsc.net.Network_Base").getDeclaredConstructor();
            Class<?> factoryClass = Class.forName("sun.reflect.ReflectionFactory");
            Object factory = factoryClass.getMethod("getReflectionFactory").invoke(null);
            Constructor<?> make = (Constructor<?>) factoryClass
                    .getMethod("newConstructorForSerialization", Class.class, Constructor.class)
                    .invoke(factory, socket, base);
            make.setAccessible(true);
            Object s = make.newInstance();
            Minimap.set(s, "closed", true);
            return s;
        }

        private static Object call(Object o, String name, Class<?>[] types, Object... args) throws Exception {
            for (Class<?> k = o.getClass(); k != null; k = k.getSuperclass()) {
                try {
                    Method m = k.getDeclaredMethod(name, types);
                    m.setAccessible(true);
                    return m.invoke(o, args);
                } catch (NoSuchMethodException e) {
                    // the superclass's
                }
            }
            throw new NoSuchMethodException(o.getClass().getName() + "." + name);
        }

        private int i(String field) throws Exception {
            return (int) Minimap.get(mc, field);
        }

        boolean closed() throws Exception {
            return Minimap.get(mc, "currentViewMode") != gameMode;
        }

        void line(String[] w) throws Exception {
            switch (w[0]) {
                case "obj", "wall" -> {
                    ByteArrayOutputStream b = new ByteArrayOutputStream();
                    for (int k = 1; k + 3 < w.length; k += 4) {
                        int id = n(w[k + 2]);
                        b.write(id >> 8);
                        b.write(id);
                        b.write(n(w[k]) - selfX);
                        b.write(n(w[k + 1]) - selfZ);
                        b.write(n(w[k + 3]));
                    }
                    packet(w[0].equals("obj") ? 48 : 91, b.toByteArray());
                }
                case "clear" -> {
                    ByteArrayOutputStream b = new ByteArrayOutputStream();
                    for (int k = 1; k + 1 < w.length; k += 2) {
                        for (int d : new int[] {n(w[k]) - selfX, n(w[k + 1]) - selfZ}) {
                            b.write(d >> 8);
                            b.write(d);
                        }
                    }
                    packet(211, b.toByteArray());
                }
                case "move" -> {
                    int p = n(w[2]) / FLOOR_HEIGHT;
                    if (p != plane) {
                        area(p);
                    }
                    coords(n(w[1]), n(w[2]), -1, 0, 0, -1);
                }
                case "player" -> coords(selfX, selfZ, n(w[1]), n(w[2]), n(w[3]), -1);
                case "playerstep" -> coords(selfX, selfZ, -1, 0, 0, n(w[1]) << 4 | n(w[2]));
                case "playergone" -> coords(selfX, selfZ, -1, 0, 0, n(w[1]) << 4 | 8);
                case "npc" -> npcs(n(w[1]), n(w[2]), n(w[3]), n(w[4]), -1);
                case "npcstep" -> npcs(-1, 0, 0, 0, n(w[1]) << 4 | n(w[2]));
                case "npcgone" -> npcs(-1, 0, 0, 0, n(w[1]) << 4 | 8);
                case "death" -> packet(83, new byte[0]);
                case "appearance" -> packet(59, new byte[0]);
                case "appearance-closed" -> {
                    Minimap.set(mc, "showAppearanceChange", false);
                    steps.add("{\"panelClosed\":true}");
                }
                case "frames" -> {
                    for (int k = 0; k < n(w[1]); k++) {
                        frame();
                    }
                    steps.add("{\"frames\":" + w[1] + "}");
                }
                case "walk" -> steps.add("{\"walk\":" + json(w, 1) + ",\"packet\":" + walk(w) + "}");
                default -> throw new IllegalStateException(w[0]);
            }
        }

        /** The world's area packet (PacketHandler.java:1971-1979) for floor {@code p}. */
        void area(int p) throws Exception {
            plane = p;
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            for (int v : new int[] {0, OFFSET_X, OFFSET_Z, p, FLOOR_HEIGHT}) {
                b.write(v >> 8);
                b.write(v);
            }
            packet(25, b.toByteArray());
        }

        /**
         * The players' packet (showOtherPlayers, PacketHandler.java:1356-1447): the character at {@code x}, {@code z},
         * the players the client holds kept but for {@code change} (index × 16, then a step's direction, or 8 gone),
         * and player {@code added} (none for -1) at {@code ax}, {@code az}.
         */
        void coords(int x, int z, int added, int ax, int az, int change) throws Exception {
            Bits b = new Bits().put(11, x).put(13, z).put(4, 0);
            int count = Math.max(0, i("playerCount") - 1);
            Object[] players = (Object[]) Minimap.get(mc, "players");
            b.put(8, count);
            for (int k = 1; k <= count; k++) {
                mobChange(b, players[k], change);
            }
            if (added >= 0) {
                b.put(11, added).put(6, ax - x).put(6, az - z).put(4, 0);
            }
            selfX = x;
            selfZ = z;
            packet(191, b.bytes());
        }

        /** The NPCs' packet (showNPCs, PacketHandler.java:1811-1876), as {@link #coords} for the players. */
        void npcs(int added, int ax, int az, int id, int change) throws Exception {
            Bits b = new Bits();
            int count = i("npcCount");
            Object[] npcs = (Object[]) Minimap.get(mc, "npcs");
            b.put(8, count);
            for (int k = 0; k < count; k++) {
                mobChange(b, npcs[k], change);
            }
            if (added >= 0) {
                b.put(12, added).put(6, ax - selfX).put(6, az - selfZ).put(4, 0).put(10, id);
            }
            packet(79, b.bytes());
        }

        private static void mobChange(Bits b, Object mob, int change) throws Exception {
            if (change < 0 || (int) Minimap.get(mob, "serverIndex") != change >> 4) {
                b.put(1, 0);
            } else if ((change & 8) != 0) {
                b.put(1, 1).put(1, 1).put(2, 3);
            } else {
                b.put(1, 1).put(1, 0).put(3, change & 7);
            }
        }

        /**
         * A packet as the client reads it (checkConnection, mudclient.java:1655-1657), then the rest of its frame. A
         * client at its login screen reads none.
         */
        void packet(int opcode, byte[] payload) throws Exception {
            StringBuilder j = new StringBuilder("{\"packet\":[").append(opcode);
            for (byte v : payload) {
                j.append(',').append(v & 0xFF);
            }
            steps.add(j.append("]}").toString());
            if (closed()) {
                return;
            }
            byte[] data = (byte[]) Minimap.get(incoming, "dataBuffer");
            data[0] = (byte) opcode;
            System.arraycopy(payload, 0, data, 1, payload.length);
            Minimap.set(incoming, "packetEnd", 1);
            handler.getClass().getMethod("handlePacket", int.class, int.class)
                    .invoke(handler, opcode, payload.length + 1);
            call(mc, "handleGameInput", new Class<?>[0]);
        }

        /** A frame: handleGameInput, which reads no packet here, then moves the mobs. */
        void frame() throws Exception {
            if (!closed()) {
                call(mc, "handleGameInput", new Class<?>[0]);
            }
        }

        /** The client's collision flags, {@code [x × 96 + z]}, base64. */
        String collision() throws Exception {
            int[][] flags = (int[][]) Minimap.get(world, "collisionFlags");
            byte[] out = new byte[96 * 96];
            for (int x = 0; x < 96; x++) {
                for (int z = 0; z < 96; z++) {
                    out[x * 96 + z] = (byte) flags[x][z];
                }
            }
            return Base64.getEncoder().encodeToString(out);
        }

        /** Whether the client draws its world, and so takes a click on it (drawGame, mudclient.java:4985-5045). */
        private boolean worldDrawn() throws Exception {
            return !closed() && i("deathScreenTimeout") == 0 && !(boolean) Minimap.get(mc, "showAppearanceChange")
                    && !(boolean) Minimap.get(mc, "showSetRecoveryQuestion")
                    && !(boolean) Minimap.get(mc, "showSetContactDetails") && (boolean) Minimap.get(world, "playerAlive");
        }

        /**
         * A walk as the client's menu actions send it (mudclient.java:13181-13319, :13462-13675; the minimap's click,
         * :9293-9296), to an absolute tile or a mob: the packet as JSON, null for none.
         */
        String walk(String[] w) throws Exception {
            if (!worldDrawn()) {
                return "null";
            }
            Field start = Minimap.field(stream.getClass(), "packetStart");
            start.setInt(stream, 0);
            Minimap.set(outgoing, "packetEnd", 3);
            int baseX = i("midRegionBaseX");
            int baseZ = i("midRegionBaseZ");
            int localX = i("playerLocalX");
            int localZ = i("playerLocalZ");
            Class<?>[] walkTo = {int.class, int.class, int.class, int.class, boolean.class};
            Class<?>[] iii = {int.class, int.class, int.class};
            if (w[1].equals("mob")) {
                Object m = call(mc, w[2].equals("npc") ? "getServerNPC" : "getServerPlayer", new Class<?>[] {int.class},
                        n(w[3]));
                if (m == null) {
                    return "null";
                }
                int tile = 128;
                call(mc, "walkToActionSource", walkTo, localX, localZ, ((int) Minimap.get(m, "currentX") - 64) / tile,
                        ((int) Minimap.get(m, "currentZ") - 64) / tile, true);
            } else {
                int x = n(w[2]) - baseX;
                int z = n(w[3]) - baseZ;
                switch (w[1]) {
                    case "tile", "minimap" -> call(mc, "walkToActionSource", walkTo, localX, localZ, x, z, false);
                    case "item" -> call(mc, "walkToGroundItem", walkTo, localX, localZ, x, z, true);
                    case "object" -> call(mc, "walkToObject", new Class<?>[] {int.class, int.class, int.class,
                        int.class, int.class}, x, z, n(w[5]), 5126, n(w[4]));
                    case "boundary" -> call(mc, "walkToWall", iii, x, z, n(w[5]));
                    default -> throw new IllegalStateException("walk " + w[1]);
                }
            }
            int end = start.getInt(stream);
            if (end == 0) {
                return "null";
            }
            byte[] data = (byte[]) Minimap.get(outgoing, "dataBuffer");
            int length = (data[0] & 0xFF) << 8 | data[1] & 0xFF;
            if (length + 2 != end || (end - 7) % 2 != 0) {
                throw new IllegalStateException("walk " + String.join(" ", w) + ": " + end + " bytes, one packet of "
                        + length);
            }
            StringBuilder steps = new StringBuilder();
            for (int k = 7; k < end; k += 2) {
                steps.append(k > 7 ? "," : "").append('[').append(data[k]).append(',').append(data[k + 1]).append(']');
            }
            StringBuilder bytes = new StringBuilder();
            for (int k = 0; k < end; k++) {
                bytes.append(k > 0 ? "," : "").append(data[k] & 0xFF);
            }
            return "{\"opcode\":" + (data[2] & 0xFF) + ",\"x\":" + ((data[3] & 0xFF) << 8 | data[4] & 0xFF) + ",\"z\":"
                    + ((data[5] & 0xFF) << 8 | data[6] & 0xFF) + ",\"steps\":[" + steps + "],\"bytes\":[" + bytes + "]}";
        }
    }
}
