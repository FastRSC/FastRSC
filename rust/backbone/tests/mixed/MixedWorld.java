import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.social.Wire;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.Notice;
import fastrsc.server.social.StaffOrder;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;

/**
 * World 1 of rust/backbone/tests/mixed_bus.rs: a Java deployment's world on the database the Rust test made, its bus in
 * the database stepped, beside the Rust deployment's worlds. {@code MixedWorld.java <host:port> <user> <database>}
 * registers world 1 and prints {@code ready <instance>}; then it takes one command a line on its standard input and
 * answers each with lines ending in {@code end}:
 *
 * <ul>
 *   <li>{@code post}: world 1's messages ({@link #posts}); {@code retire}: its presence retired;
 *   <li>{@code flush}, {@code catchup}: a step's halves;
 *   <li>{@code arrived}: what arrived, a line each: a message's id, sender, instance, destination, kind, body (hex) and
 *       key, whether its body is the bytes this side writes for the message world 2 posts in that place, and whether
 *       this side reads it and writes it again as the same bytes; a world-down's world and instance; a resync's head;
 *   <li>{@code grave}: a message posted and flushed, which a world declared down cannot write;
 *   <li>{@code beat}: a heartbeat, the worlds it reaped; {@code fenced}: whether its endpoint is fenced, and the world;
 *   <li>{@code close}: the world and its deployment closed, and the program ends.
 * </ul>
 */
public class MixedWorld {

    static final HexFormat HEX = HexFormat.of();

    /** World {@code world}'s messages, as each side posts them for its world: {@code other} is the other world. */
    static List<Message> posts(int world, int other, String name, long hash) {
        List<Message> out = new ArrayList<>();
        out.add(Message.of(Message.EVERY_WORLD, Wire.PRESENCE, presence(world, name, hash)).keyed(hash, 1, 1, false));
        out.add(Message.of(Message.EVERY_WORLD, Wire.NOTICE_ALL, Wire.notice(0, new Notice.LoggedIn(hash))));
        out.add(Message.of(other, Wire.NOTICE_ONE,
                Wire.notice(hash + 1, new Notice.PrivateMessage(hash, name, 2, "hi é😀 from " + name, 3, world))));
        out.add(Message.of(Message.EVERY_WORLD, Wire.CLAN,
                Wire.clan(new Wire.ClanMessage(new ClanOp.Create(world, "Clan " + name, "T" + world, name), true, world, 1))));
        out.add(Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(new Wire.Account("radium", name, "", world))));
        out.add(Message.of(Message.EVERY_WORLD, Wire.STAFF,
                Wire.staff(new Wire.Staff("radium", new StaffOrder.Told(name, List.of("line 😀 " + world))))));
        out.add(Wire.mapYield(other, name));
        out.add(Message.of(Message.EVERY_WORLD, Wire.PRESENCE, presence(world, name, hash)).keyed(hash, 1, 1, true));
        return out;
    }

    static byte[] presence(int world, String name, long hash) {
        return Wire.presence(new Wire.Presence(hash, 1, world, 0, "World " + world, name, "", 0, false, false, 0, world,
                new long[] {hash + 1}, new long[0], true, 1));
    }

    /** What this side reads of {@code m}, written again. */
    static byte[] again(Message m) {
        byte[] b = m.body();
        return switch (m.kind()) {
            case Wire.PRESENCE -> Wire.presence(Wire.presence(b));
            case Wire.NOTICE_ALL, Wire.NOTICE_ONE -> Wire.notice(Wire.noticeTo(b), Wire.notice(b));
            case Wire.CLAN -> Wire.clan(Wire.clan(b));
            case Wire.ACCOUNT -> Wire.account(Wire.account(b));
            case Wire.STAFF -> Wire.staff(Wire.staff(b));
            case Wire.MAP_YIELD -> Wire.mapYield(m.to(), Wire.mapYield(b)).body();
            default -> b;
        };
    }

    public static void main(String[] args) throws Exception {
        Database db = Database.open(Database.Config.of("jdbc:postgresql://" + args[0] + "/" + args[2], args[1], null, "mixed java")
                .withPool(4));
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        d.defineRealm("radium");
        WorldNode one = d.register(1, "One", "radium", false);
        System.out.println("ready " + one.instance());
        System.out.println("end");
        System.out.flush();
        List<Message> mine = posts(1, 2, "Alice", 111);
        List<Message> theirs = posts(2, 1, "Bob", 222);
        Map<Integer, Integer> next = new HashMap<>();
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        for (String line; (line = in.readLine()) != null; ) {
            List<String> out = new ArrayList<>();
            switch (line) {
                case "post" -> {
                    for (Message m : mine.subList(0, mine.size() - 1)) {
                        one.endpoint().post(m);
                    }
                }
                case "retire" -> one.endpoint().post(mine.getLast());
                case "flush" -> one.endpoint().flush().join();
                case "catchup" -> one.endpoint().catchUp().join();
                case "arrived" -> {
                    for (Endpoint.Delivery delivery : one.endpoint().arrived()) {
                        out.add(switch (delivery) {
                            case Endpoint.Delivery.Received r -> {
                                Message m = r.message();
                                String key = m.key() == null ? "-"
                                        : m.key().key() + "/" + m.key().scope() + "@" + m.key().epoch() + (m.key().retire() ? "/retire" : "");
                                String same = "-";
                                if (m.from() == 2) {
                                    int at = next.merge(2, 1, Integer::sum) - 1;
                                    same = at < theirs.size() && Arrays.equals(theirs.get(at).body(), m.body()) ? "same" : "differs";
                                }
                                String readBack = Arrays.equals(again(m), m.body()) ? "again" : "not-again";
                                yield "msg " + m.id() + " " + m.from() + " " + m.instance() + " " + m.to() + " " + m.kind() + " "
                                        + HEX.formatHex(m.body()) + " " + key + " " + same + " " + readBack;
                            }
                            case Endpoint.Delivery.WorldDown w -> "down " + w.world() + " " + w.instance();
                            case Endpoint.Delivery.Resync r -> "resync " + r.snapshot().head();
                        });
                    }
                }
                case "grave" -> {
                    one.endpoint().post(Message.of(Message.EVERY_WORLD, 7, "from the grave".getBytes(StandardCharsets.UTF_8)));
                    one.endpoint().flush().join();
                }
                case "beat" -> out.add("reaped " + one.heartbeat());
                case "fenced" -> out.add("fenced " + one.endpoint().fenced() + " " + one.fenced());
                case "close" -> {
                    one.close();
                    d.close();
                }
                default -> out.add("unknown " + line);
            }
            for (String o : out) {
                System.out.println(o);
            }
            System.out.println("end");
            System.out.flush();
            if (line.equals("close")) {
                return;
            }
        }
    }
}
