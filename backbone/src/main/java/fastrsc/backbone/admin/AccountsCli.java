package fastrsc.backbone.admin;

import java.io.BufferedReader;
import java.io.Console;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;

/**
 * The operator's account tools, beside {@code ImportCli}, on the same config file ({@link Operator}):
 *
 * <pre>
 * AccountsCli &lt;config.properties&gt; lookup &lt;name&gt;
 * AccountsCli &lt;config.properties&gt; name &lt;name&gt;
 * AccountsCli &lt;config.properties&gt; create &lt;name&gt; [--ip &lt;address&gt;] [--password-file &lt;file&gt;] [--admin-only] [--user &lt;user&gt;]
 * AccountsCli &lt;config.properties&gt; password &lt;name&gt; [--password-file &lt;file&gt;]
 * AccountsCli &lt;config.properties&gt; group &lt;name&gt; &lt;group id or name&gt; [--owner]
 * AccountsCli &lt;config.properties&gt; ban &lt;name&gt; &lt;minutes, -1 for good&gt; [--by &lt;who&gt;]
 * AccountsCli &lt;config.properties&gt; unban &lt;name&gt;
 * AccountsCli &lt;config.properties&gt; mute &lt;name&gt; &lt;minutes, -1 for good, 0 lifts&gt; [--global-chat]
 * AccountsCli &lt;config.properties&gt; rename &lt;name&gt; &lt;new name&gt; [--inappropriate] [--reason &lt;text&gt;] [--by &lt;who&gt;] [--admin-only]
 * AccountsCli &lt;config.properties&gt; tokens &lt;names file&gt; --out &lt;file&gt; [--days &lt;n&gt;]
 * </pre>
 *
 * {@code tokens} mints a login token for each account named in the file, one a line, for bots that open their channels
 * of the bot transport with one (docs/bot-transport.md §4), valid {@code --days} (30 unless set) and as long again after
 * each use, and writes them to {@code --out}, made readable by its owner alone, as {@code name<TAB>token} lines; a token
 * is never printed.
 *
 * A password is read from {@code --password-file}'s first line, else asked twice on the console without echo, else read
 * from standard input's first line; it is never an argument, which other users of the box could read. The password, the
 * group, a ban and a mute are the account's user's, so every account of that user's, in every realm
 * (docs/2026-11-27-users-and-accounts.md): {@code create} alone makes the account a user of its own with the password,
 * as a registration does, and {@code create --user} gives it to a user ({@code UsersCli}'s reference: {@code #<id>},
 * {@code <provider>:<subject>} or an account's name), whose password it takes, asking none; a rename of a player online is made at their logout. A refusal (a
 * rename of an account held by a world that is down, a name taken or against the rules, a group above the operator's)
 * prints why and exits 1; a usage error exits 2. {@code --admin-only} gives a name only an Admin or the operator gives
 * ({@link fastrsc.server.login.AdminOnlyNames}), which is refused without it.
 */
public final class AccountsCli {

    private AccountsCli() {}

    public static void main(String[] args) throws Exception {
        int code = run(args, System.out, System.err);
        if (code != 0) {
            System.exit(code);
        }
    }

    /** The command's exit code: 0 done, 1 refused, 2 a usage error. */
    public static int run(String[] args, PrintStream out, PrintStream err) throws Exception {
        if (args.length < 3) {
            usage(err);
            return 2;
        }
        Args a;
        try {
            a = new Args(args);
        } catch (Usage e) {
            err.println(e.getMessage());
            usage(err);
            return 2;
        }
        Path tmp = Path.of(System.getProperty("java.io.tmpdir"));
        try (Operator op = Operator.open(Path.of(args[0]), tmp)) {
            Accounts accounts = op.accounts();
            String command = args[1];
            List<String> pos = a.positional;
            try {
                switch (command) {
                    case "lookup" -> {
                        need(pos, 1);
                        print(out, accounts.lookup(pos.get(0)));
                    }
                    case "name" -> {
                        need(pos, 1);
                        Accounts.NameCheck n = accounts.nameCheck(pos.get(0));
                        out.println(n.available() ? n.name() + " is free" : n.name() + " cannot be taken: " + n.reason());
                        return n.available() ? 0 : 1;
                    }
                    case "create" -> {
                        need(pos, 1);
                        String ref = a.option("--user", null);
                        Accounts.Account made;
                        if (ref != null) {
                            Long user = accounts.users().resolve(ref);
                            if (user == null) {
                                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user " + ref);
                            }
                            made = accounts.createFor(user, pos.get(0), a.option("--ip", "0.0.0.0"), a.flag("--admin-only"));
                        } else {
                            made = accounts.create(pos.get(0), password(a, err), a.option("--ip", "0.0.0.0"), a.flag("--admin-only"));
                        }
                        out.println("made " + made.username() + " (identity " + made.id() + ", user #" + made.userId() + "); each realm"
                                + " makes its character at the first login there");
                    }
                    case "password" -> {
                        need(pos, 1);
                        accounts.setPassword(pos.get(0), password(a, err));
                        out.println("set the game password of " + pos.get(0) + "'s user, which every account of theirs logs in with");
                    }
                    case "group" -> {
                        need(pos, 2);
                        Accounts.GroupChange g = accounts.setGroup(pos.get(0), pos.get(1), a.flag("--owner"));
                        out.println("set " + g.username() + " to group " + g.after() + " (" + groupName(g.after()) + ") from " + g.before());
                    }
                    case "ban" -> {
                        need(pos, 2);
                        Accounts.Ban b = accounts.ban(pos.get(0), Long.parseLong(pos.get(1)), a.option("--by", "operator"));
                        out.println("banned " + pos.get(0) + " in every realm " + until(b.until()));
                    }
                    case "unban" -> {
                        need(pos, 1);
                        int n = accounts.unban(pos.get(0));
                        out.println("lifted " + n + " ban" + (n == 1 ? "" : "s") + " of " + pos.get(0));
                    }
                    case "mute" -> {
                        need(pos, 2);
                        Accounts.Mute m = accounts.mute(pos.get(0), Long.parseLong(pos.get(1)), a.flag("--global-chat"));
                        String what = pos.get(0) + (m.globalOnly() ? "'s global chat" : "") + " in every realm";
                        out.println(m.until() == 0 ? "lifted the mute of " + what : "muted " + what + " " + until(m.until()));
                    }
                    case "rename" -> {
                        need(pos, 2);
                        Accounts.Rename r = accounts.rename(pos.get(0), pos.get(1), a.flag("--inappropriate"), a.option("--reason", ""),
                                a.option("--by", "operator"), a.flag("--admin-only"));
                        out.println((r.atLogout() ? r.from() + " is online: renamed to " + r.to() + " at their logout" : "renamed " + r.from()
                                + " to " + r.to()) + " (change type " + r.changeType() + ", former name \"" + r.formerName() + "\")");
                    }
                    case "tokens" -> {
                        need(pos, 1);
                        String to = a.option("--out", null);
                        if (to == null) {
                            throw new Usage("tokens needs --out <file>");
                        }
                        long days = Long.parseLong(a.option("--days", "30"));
                        if (days < 1 || days > 3650) {
                            throw new Usage("--days is 1 to 3650, not " + days);
                        }
                        List<String> names = Files.readAllLines(Path.of(pos.get(0))).stream().map(String::trim)
                                .filter(s -> !s.isEmpty() && !s.startsWith("#")).toList();
                        java.util.Map<String, String> minted = accounts.mintLoginTokens(names, days * 86_400_000L);
                        Path file = Path.of(to);
                        Files.deleteIfExists(file);
                        Files.createFile(file, java.nio.file.attribute.PosixFilePermissions.asFileAttribute(
                                java.nio.file.attribute.PosixFilePermissions.fromString("rw-------")));
                        StringBuilder b = new StringBuilder();
                        minted.forEach((name, token) -> b.append(name).append('\t').append(token).append('\n'));
                        Files.writeString(file, b);
                        out.println("minted " + minted.size() + " login token" + (minted.size() == 1 ? "" : "s") + " valid " + days
                                + " days into " + file);
                    }
                    default -> {
                        usage(err);
                        return 2;
                    }
                }
            } catch (Accounts.Refused e) {
                err.println("refused: " + e.getMessage());
                return 1;
            } catch (Usage | NumberFormatException e) {
                err.println(e.getMessage());
                usage(err);
                return 2;
            }
        }
        return 0;
    }

    private static String groupName(int group) {
        return fastrsc.backbone.importer.ImportPolicy.GROUPS.getOrDefault(group, "unknown");
    }

    private static String until(long until) {
        return until == -1 ? "for good" : "until " + Instant.ofEpochMilli(until);
    }

    private static void print(PrintStream out, Accounts.Account a) {
        out.println(a.username() + " (identity " + a.id() + ", user #" + a.userId() + ")" + (a.formerName().isEmpty() ? ""
                : ", formerly " + a.formerName()));
        out.println("  made " + Instant.ofEpochSecond(a.createdAt()) + " from " + a.creationIp());
        out.println("  " + (a.session() == null ? "offline" : "online on world " + a.session().world() + " (" + a.session().worldName() + ")"
                + (a.session().live() ? "" : ", its heartbeat stale")));
        out.println("  group " + a.group() + " (" + a.groupName() + ")" + (a.bannedUntil() != 0 ? ", banned " + until(a.bannedUntil()) : "")
                + (a.muteExpires() != 0 ? ", muted " + until(a.muteExpires()) : "")
                + (a.globalMute() != 0 && a.globalMute() != a.muteExpires() ? ", global chat muted " + until(a.globalMute()) : ""));
        for (Accounts.Character c : a.characters()) {
            out.println("  " + c.realm() + ": character " + c.id() + ", last login "
                    + (c.lastLogin() == 0 ? "never" : Instant.ofEpochSecond(c.lastLogin()) + " from " + c.lastIp()));
        }
        if (a.characters().isEmpty()) {
            out.println("  no character yet");
        }
        for (Accounts.FormerName f : a.formerNames()) {
            out.println("  was " + f.name() + " until " + Instant.ofEpochSecond(f.changedAt()) + " (change type " + f.changeType() + ", by "
                    + f.changedBy() + (f.reason().isBlank() ? "" : ": " + f.reason()) + ")");
        }
        for (Accounts.Import i : a.imports()) {
            out.println("  imported from " + i.sourceServer() + " #" + i.sourceAccount() + " " + i.sourceUsername() + " into " + i.realm());
        }
        out.println("  recovery questions " + (a.recoveryQuestions() ? "set (no password is recovered with them)" : "not set"));
    }

    /** The password: the file's first line, else the console twice, else standard input's first line. */
    private static String password(Args a, PrintStream err) throws IOException {
        return password(a.option("--password-file", null), err);
    }

    /** The password: {@code file}'s first line when named, else the console twice, else standard input's first line. */
    static String password(String file, PrintStream err) throws IOException {
        if (file != null) {
            return Files.readString(Path.of(file)).lines().findFirst().orElse("");
        }
        Console console = System.console();
        if (console != null) {
            char[] first = console.readPassword("Password: ");
            char[] again = console.readPassword("Again: ");
            if (first == null || again == null || !new String(first).equals(new String(again))) {
                throw new Usage("the two passwords differ");
            }
            return new String(first);
        }
        String line = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8)).readLine();
        if (line == null) {
            throw new Usage("no password on standard input");
        }
        return line;
    }

    private static void need(List<String> pos, int n) {
        if (pos.size() != n) {
            throw new Usage("expected " + n + " argument" + (n == 1 ? "" : "s") + ", got " + pos);
        }
    }

    private static final class Usage extends RuntimeException {
        Usage(String why) {
            super(why, null, false, false);
        }
    }

    /** The arguments after the config and the command: options with a value, flags, and the rest in order. */
    private static final class Args {
        private static final List<String> WITH_VALUE = List.of("--ip", "--password-file", "--by", "--reason", "--user", "--out", "--days");
        private static final List<String> FLAGS = List.of("--owner", "--global-chat", "--inappropriate", "--admin-only");
        final List<String> positional = new ArrayList<>();
        final java.util.Map<String, String> options = new java.util.HashMap<>();

        Args(String[] args) {
            for (int i = 2; i < args.length; i++) {
                String s = args[i];
                if (WITH_VALUE.contains(s)) {
                    if (i + 1 >= args.length) {
                        throw new Usage(s + " needs a value");
                    }
                    options.put(s, args[++i]);
                } else if (FLAGS.contains(s)) {
                    options.put(s, "");
                } else if (s.startsWith("--")) {
                    throw new Usage("no option " + s);
                } else {
                    positional.add(s);
                }
            }
        }

        String option(String name, String otherwise) {
            return options.getOrDefault(name, otherwise);
        }

        boolean flag(String name) {
            return options.containsKey(name);
        }
    }

    private static void usage(PrintStream err) {
        err.println("AccountsCli <config.properties> tokens <names file> --out <file> [--days <n>]");
        err.println("AccountsCli <config.properties> lookup <name>");
        err.println("AccountsCli <config.properties> name <name>");
        err.println("AccountsCli <config.properties> create <name> [--ip <address>] [--password-file <file>] [--admin-only] [--user <user>]");
        err.println("AccountsCli <config.properties> password <name> [--password-file <file>]");
        err.println("AccountsCli <config.properties> group <name> <group id or name> [--owner]");
        err.println("AccountsCli <config.properties> ban <name> <minutes, -1 for good> [--by <who>]");
        err.println("AccountsCli <config.properties> unban <name>");
        err.println("AccountsCli <config.properties> mute <name> <minutes, -1 for good, 0 lifts> [--global-chat]");
        err.println("AccountsCli <config.properties> rename <name> <new name> [--inappropriate] [--reason <text>] [--by <who>] [--admin-only]");
    }
}
