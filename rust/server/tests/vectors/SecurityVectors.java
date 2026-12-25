import fastrsc.server.Handoff;
import fastrsc.server.NotBuilt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.protocol.Inbound;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;

/**
 * The security settings' packets against the Java server's own {@code Packets} and {@code Logins}: the PacketVectors
 * world, its security the server's {@code Logins} on a store that keeps one account's security rows in memory and
 * writes each call it is asked. tests/security.rs holds the Rust port to every line.
 *
 * <p>{@code java -cp <server jar> rust/server/tests/vectors/SecurityVectors.java run <data root>
 * rust/server/tests/vectors/security.script > rust/server/tests/vectors/security.txt}
 *
 * <p>Beside PacketVectors' operations: {@code security <on|off>} builds the {@code Logins} with
 * {@code account_recovery} on or off; {@code stored <row> <days ago|->} sets the store's password text, recovery
 * questions, pending change or contact details, made that many days before now, or removes them; {@code storefail
 * <call>} fails the store's next such call; {@code sec <k> <op> <passwords> <questions> <answers> <details>} gives
 * player k a SecuritySettings packet, each array {@code ~} for none or its texts in hex joined by commas, {@code -}
 * for an empty text; {@code pin <k> <pin>} asks the logins to check player k's bank PIN, as content's
 * {@code Functions} does; {@code run} is a between-ticks pass of the login executor; {@code asked <k> <op>} writes whether
 * the request the handler kept under the op has been processed.
 *
 * <p>For a connection with no player, run on recovery.script the same way: {@code rsa <e> <n> <d>} is the login pair
 * the logins decrypt with; {@code connect <k> <host> <port> <custom|authentic>} makes connection k, whose writes and
 * close are written; {@code frame <k> <opcode> <hex>} hands its login handler a packet; {@code account} sets whether
 * the account is online ({@code account online true|false}) or missing ({@code account noaccount true|false}), and
 * the recovery questions' previous and earlier passwords ({@code account previous|earlier <hex|~>}) and their answers
 * ({@code account answers <hex,...>}) as a recovery attempt reads them.
 *
 * <p>registration.script runs the same way for an authentic client's registration: {@code account exists <name>} gives
 * the store an account of that name, {@code account registered <n>} the count of accounts its host made in the last hour.
 */
public final class SecurityVectors {
    static final HexFormat HEX = HexFormat.of();
    static Logins logins;
    static Store store;

    static final class Store implements CharacterStore {
        String password = "oldpw";
        Recovery recovery;
        Recovery pending;
        ContactDetails details;
        String failing;
        boolean online;
        boolean noAccount;
        String previous;
        String earlier;
        List<String> answers;
        final java.util.Set<String> accounts = new java.util.TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        int registered;

        void say(String line) {
            PacketVectors.out.println("store " + line);
        }

        <T> CompletableFuture<T> answer(String call, T value) {
            if (call.equals(failing)) {
                failing = null;
                say("  -> refused");
                return CompletableFuture.failedFuture(new IllegalStateException("refused"));
            }
            return CompletableFuture.completedFuture(value);
        }

        static String shown(Recovery r) {
            return r == null ? "none" : String.join("|", r.questions()) + " " + String.join("|", r.answers()) + " " + r.dateSet() + " "
                    + r.ipSet();
        }

        static String shown(ContactDetails d) {
            return d == null ? "none" : d.fullName() + "|" + d.zipCode() + "|" + d.country() + "|" + d.email() + " " + d.dateModified()
                    + " " + d.ip();
        }

        @Override
        public CompletableFuture<Optional<LoginData>> loginData(String username) {
            say("loginData " + username);
            return answer("loginData", Optional.of(new LoginData(password, "", 0)));
        }

        @Override
        public CompletableFuture<Optional<ContactDetails>> contactDetails(String username) {
            say("contactDetails " + username + " -> " + shown(details));
            return answer("contactDetails", Optional.ofNullable(details));
        }

        @Override
        public CompletableFuture<Void> putContactDetails(String username, ContactDetails d, boolean insert) {
            say("putContactDetails " + username + " " + insert + " " + shown(d));
            CompletableFuture<Void> f = answer("putContactDetails", null);
            if (!f.isCompletedExceptionally()) {
                details = d;
            }
            return f;
        }

        @Override
        public CompletableFuture<Void> changePassword(String username, String hash, String previous) {
            say("changePassword " + username + " " + hash + " " + previous);
            CompletableFuture<Void> f = answer("changePassword", null);
            if (!f.isCompletedExceptionally()) {
                password = hash;
            }
            return f;
        }

        @Override
        public CompletableFuture<Optional<Recovery>> recovery(String username, boolean pending) {
            Recovery r = pending ? this.pending : recovery;
            say("recovery " + username + " " + pending + " -> " + shown(r));
            return answer("recovery", Optional.ofNullable(r));
        }

        @Override
        public CompletableFuture<Void> addRecovery(String username, Recovery r, boolean pending) {
            say("addRecovery " + username + " " + pending + " " + shown(r));
            CompletableFuture<Void> f = answer("addRecovery", null);
            if (!f.isCompletedExceptionally()) {
                if (pending) {
                    this.pending = r;
                } else {
                    recovery = r;
                }
            }
            return f;
        }

        @Override
        public CompletableFuture<Void> cancelRecoveryChange(String username) {
            say("cancelRecoveryChange " + username);
            CompletableFuture<Void> f = answer("cancelRecoveryChange", null);
            if (!f.isCompletedExceptionally()) {
                pending = null;
            }
            return f;
        }

        @Override
        public CompletableFuture<Void> addSecurityChange(String username, SecurityChange c) {
            say("addSecurityChange " + username + " " + c.event() + " " + c.timeSec() + " " + c.ip() + " " + c.message());
            return answer("addSecurityChange", null);
        }

        @Override
        public CompletableFuture<Optional<ForRecovery>> forRecovery(String username) {
            Recovery r = recovery == null ? null
                    : new Recovery(recovery.questions(), answers == null ? recovery.answers() : answers, recovery.dateSet(), recovery.ipSet(),
                            previous, earlier);
            say("forRecovery " + username + " -> " + (noAccount ? "none" : shown(r) + " " + previous + " " + earlier + " " + online));
            return answer("forRecovery", noAccount ? Optional.empty()
                    : Optional.of(new ForRecovery(new LoginData(password, "", 0), Optional.ofNullable(r), online)));
        }

        @Override
        public CompletableFuture<Void> addRecoveryAttempt(String username, long timeSec, String ip) {
            say("addRecoveryAttempt " + username + " " + timeSec + " " + ip);
            return answer("addRecoveryAttempt", null);
        }

        @Override
        public Asked saveAll(List<ToSave> rows) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void close() {}

        @Override
        public CompletableFuture<Optional<fastrsc.server.persist.CharacterRow>> load(String username) {
            boolean found = accounts.contains(username);
            say("load " + username + " -> " + (found ? "found" : "none"));
            return answer("load", found ? Optional.of(row(accounts.size(), username, "", "0.0.0.0", 0, 0, new int[18], new int[18]))
                    : Optional.empty());
        }

        @Override
        public CompletableFuture<fastrsc.server.persist.CharacterRow> create(fastrsc.server.persist.NewCharacter c) {
            say("create " + c.username() + " " + c.password() + " " + c.creationIp() + " " + c.lastIp() + " " + c.groupId() + " "
                    + c.x() + " " + c.y() + " " + c.createdAt() + " " + c.lastLogin() + " " + java.util.Arrays.toString(c.level()) + " "
                    + java.util.Arrays.toString(c.xp()));
            CompletableFuture<fastrsc.server.persist.CharacterRow> f = answer("create",
                    row(accounts.size() + 1, c.username(), c.password(), c.lastIp(), c.x(), c.y(), c.level(), c.xp()));
            if (!f.isCompletedExceptionally()) {
                accounts.add(c.username());
            }
            return f;
        }

        /** A row of the players table's defaults (core.sqlite:234-275), as a made account's reads. */
        static fastrsc.server.persist.CharacterRow row(long id, String username, String password, String lastIp, int x, int y, int[] level,
                int[] xp) {
            long[] exp = new long[xp.length];
            for (int i = 0; i < xp.length; i++) {
                exp[i] = xp[i];
            }
            return new fastrsc.server.persist.CharacterRow(id, username, password, 10, x, y, 0, 0, lastIp, 0, 0, 0, level.clone(),
                    level.clone(), exp, List.of(), List.of(), List.of(), new java.util.TreeMap<>(), new java.util.TreeMap<>(),
                    java.util.Map.of(), new fastrsc.server.persist.CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true), null, null, null,
                    List.of(), List.of(), null, null, 0, 0, null);
        }

        @Override
        public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            say("registeredSince " + ip + " " + sinceSec + " -> " + registered);
            return answer("registeredSince", registered);
        }

        @Override
        public CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> save(fastrsc.server.persist.CharacterRow row) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }
    }

    static void security(String[] a) {
        var world = PacketVectors.world;
        store = new Store();
        logins = new Logins(world, store, Handoff.waiting(NotBuilt.STOPPING), SkillTable.of(world.config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        logins.log = line -> PacketVectors.out.println("log " + line);
        logins.filter = new fastrsc.server.net.PacketFilter(world.config, world::gameTime, world::wallTime,
                line -> PacketVectors.out.println("log " + line));
        logins.accountRecovery = a[1].equals("on");
        world.security = logins;
    }

    static void stored(String[] a) {
        long now = PacketVectors.world.wallTime() / 1000;
        boolean none = a[2].equals("-");
        long at = none ? 0 : now - Long.parseLong(a[2]) * 86400;
        List<String> five = List.of("q1", "q2", "q3", "q4", "q5");
        switch (a[1]) {
            case "password" -> store.password = a[2];
            case "recovery" -> store.recovery = none ? null : new CharacterStore.Recovery(five, five, at, "10.0.0.9", null, null);
            case "pending" -> store.pending = none ? null : new CharacterStore.Recovery(five, five, at, "10.0.0.9", null, null);
            case "details" -> store.details = none ? null : new CharacterStore.ContactDetails("Old Name", "1234", "NL", "old@example.org", at,
                    "10.0.0.9");
            default -> throw new IllegalArgumentException(a[1]);
        }
    }

    static String[] texts(String s) {
        if (s.equals("~")) {
            return null;
        }
        String[] parts = s.split(",", -1);
        String[] out = new String[parts.length];
        for (int i = 0; i < parts.length; i++) {
            out[i] = parts[i].equals("-") ? "" : new String(HEX.parseHex(parts[i]), StandardCharsets.UTF_8);
        }
        return out;
    }

    static void sec(String[] a) {
        Player q = PacketVectors.p(a[1]);
        Inbound.Op op = Inbound.Op.valueOf(a[2]);
        Inbound in = new Inbound.SecuritySettings(op, texts(a[3]), texts(a[4]), texts(a[5]), texts(a[6]));
        try {
            PacketVectors.packets.handle(q, in);
            PacketVectors.out.println("in ok");
        } catch (RuntimeException e) {
            PacketVectors.out.println("in " + PacketVectors.thrown(e));
        }
        PacketVectors.dump();
    }

    static void asked(String[] a) {
        Player q = PacketVectors.p(a[1]);
        Object r = q.attributes.get(a[2]);
        PacketVectors.out.println("asked p" + q.index + " " + a[2] + " "
                + (r == null ? "none" : ((fastrsc.server.login.GenericRequest) r).processed()));
    }

    static void account(String[] a) {
        switch (a[1]) {
            case "online" -> store.online = Boolean.parseBoolean(a[2]);
            case "noaccount" -> store.noAccount = Boolean.parseBoolean(a[2]);
            case "previous" -> store.previous = a[2].equals("~") ? null : texts(a[2])[0];
            case "earlier" -> store.earlier = a[2].equals("~") ? null : texts(a[2])[0];
            case "answers" -> store.answers = List.of(texts(a[2]));
            case "exists" -> store.accounts.add(a[2]);
            case "registered" -> store.registered = Integer.parseInt(a[2]);
            default -> throw new IllegalArgumentException(a[1]);
        }
    }

    static fastrsc.server.login.RsaKeys keys;
    static final java.util.Map<Integer, Object> sessions = new java.util.HashMap<>();

    static void rsa(String[] a) throws Exception {
        java.math.BigInteger e = new java.math.BigInteger(a[1]);
        java.math.BigInteger n = new java.math.BigInteger(a[2]);
        java.math.BigInteger d = new java.math.BigInteger(a[3]);
        java.security.KeyFactory f = java.security.KeyFactory.getInstance("RSA");
        keys = new fastrsc.server.login.RsaKeys(
                (java.security.interfaces.RSAPublicKey) f.generatePublic(new java.security.spec.RSAPublicKeySpec(n, e)),
                (java.security.interfaces.RSAPrivateKey) f.generatePrivate(new java.security.spec.RSAPrivateKeySpec(n, d)));
    }

    static void connect(String[] a) throws Exception {
        int k = Integer.parseInt(a[1]);
        String host = a[2];
        int port = Integer.parseInt(a[3]);
        var client = a[4].equals("custom") ? fastrsc.server.net.FrameDecoder.Client.CUSTOM : fastrsc.server.net.FrameDecoder.Client.AUTHENTIC;
        var c = (fastrsc.server.net.Connection) java.lang.reflect.Proxy.newProxyInstance(
                fastrsc.server.net.Connection.class.getClassLoader(), new Class<?>[] {fastrsc.server.net.Connection.class},
                (proxy, m, args) -> switch (m.getName()) {
                    case "ordinal", "hashCode" -> k;
                    case "hostAddress" -> host;
                    case "clientPort" -> port;
                    case "client" -> client;
                    case "equals" -> proxy == args[0];
                    case "toString" -> "connection " + k;
                    case "write" -> {
                        if (args.length != 1) {
                            throw new UnsupportedOperationException("write of " + args.length);
                        }
                        PacketVectors.out.println("conn " + k + " write " + HEX.formatHex((byte[]) args[0]));
                        yield null;
                    }
                    case "close" -> {
                        PacketVectors.out.println("conn " + k + " close");
                        yield null;
                    }
                    default -> {
                        if (m.getReturnType() == boolean.class) {
                            yield false;
                        }
                        throw new UnsupportedOperationException(m.getName());
                    }
                });
        var made = Class.forName("fastrsc.server.login.Session").getDeclaredConstructor(fastrsc.server.net.Connection.class);
        made.setAccessible(true);
        sessions.put(k, made.newInstance(c));
    }

    static void frame(String[] a) {
        var s = (fastrsc.server.login.Session) sessions.get(Integer.parseInt(a[1]));
        byte[] payload = HEX.parseHex(a[3]);
        s.loginFrame = new fastrsc.server.net.Frame(Integer.parseInt(a[2]), payload, payload.length, false, payload.length);
        try {
            logins.submit(s, keys);
        } catch (RuntimeException e) {
            PacketVectors.out.println("frame " + PacketVectors.thrown(e));
        }
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        PacketVectors.out = out;
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                out.println("log " + (at < 0 ? text : text.substring(text.indexOf(": ", at) + 2)));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[1]);
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            String[] a = line.split(" ");
            switch (a[0]) {
                case "security" -> security(a);
                case "stored" -> stored(a);
                case "storefail" -> store.failing = a[1];
                case "sec" -> sec(a);
                case "run" -> {
                    try {
                        logins.runBetweenTicks();
                    } catch (RuntimeException e) {
                        out.println("run " + PacketVectors.thrown(e));
                    }
                    PacketVectors.dump();
                }
                case "asked" -> asked(a);
                case "pin" -> logins.verifyBankPin(PacketVectors.p(a[1]), a[2]);
                case "rsa" -> rsa(a);
                case "account" -> account(a);
                case "connect" -> connect(a);
                case "frame" -> frame(a);
                default -> PacketVectors.exec(dataRoot, a);
            }
        }
        out.flush();
        System.exit(0);
    }
}
