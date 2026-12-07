package fastrsc.backbone.admin;

import java.io.PrintStream;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;

/**
 * The operator's user tools (docs/2026-11-27-users-and-accounts.md), beside {@link AccountsCli}, on the same config file:
 *
 * <pre>
 * UsersCli &lt;config.properties&gt; show &lt;user&gt;
 * UsersCli &lt;config.properties&gt; new &lt;label&gt;
 * UsersCli &lt;config.properties&gt; link &lt;user&gt; &lt;provider&gt; &lt;subject&gt; [--move]
 * UsersCli &lt;config.properties&gt; unlink &lt;user&gt; &lt;provider&gt;
 * UsersCli &lt;config.properties&gt; group &lt;user&gt; &lt;group id or name&gt; [--owner]
 * UsersCli &lt;config.properties&gt; online-limit &lt;user&gt; &lt;characters per realm, or default&gt;
 * UsersCli &lt;config.properties&gt; give &lt;account&gt; &lt;user&gt; [--last]
 * UsersCli &lt;config.properties&gt; delete-user &lt;user&gt;
 * UsersCli &lt;config.properties&gt; policy [--default-online-limit &lt;n&gt;] [--accounts-need-login true|false]
 *     [--create-burst &lt;n&gt;] [--create-refill-seconds &lt;n&gt;]
 * UsersCli &lt;config.properties&gt; session &lt;user&gt; [--hours &lt;1 to 24&gt;]
 * </pre>
 *
 * {@code session} mints an ordinary website session of the user ({@link Accounts#operatorSession}), for checks and bots:
 * the session cookie's value, printed once, the last line of standard output, and never logged; what it is and until
 * when on standard error. It holds an hour unless {@code --hours} says longer, at most a day, shows on the user's Sessions card
 * as the operator's, is revoked there as any other, and is a staff row by "operator". There is no other way to mint one:
 * no route and no setting (docs/2026-11-27-users-and-accounts.md, Operator sessions).
 *
 * {@code give --last} gives away a user's last account, which a user who signs in otherwise keeps, and {@code
 * delete-user} deletes a user who owns no account and is not the last Owner ({@link Users#delete}): to move an account
 * to another user and drop the one it leaves.
 *
 * A user is named {@code #<id>}, {@code handle:<handle>}, {@code <provider>:<subject>} (a Discord user id: {@code
 * discord:80351110224678912}), {@code account:<name>}, {@code label:<label>}, or a bare name ({@link Users#resolve}). The bootstrap: {@code show
 * account:<your staff account>} gives its user's id (each account made before users is a user of its own), {@code link
 * #<id> discord <your Discord user id>} gives it your Discord login, {@code group discord:<id> Owner --owner} makes you
 * the Owner if you are not, and {@code give <account> discord:<id>} gathers another account of yours under you. A refusal prints why and exits 1;
 * a usage error exits 2. The operator acts as the Owner, and every change is a staff row by "operator".
 */
public final class UsersCli {

    private UsersCli() {}

    public static void main(String[] args) throws Exception {
        int code = run(args, System.out, System.err);
        if (code != 0) {
            System.exit(code);
        }
    }

    /** The command's exit code: 0 done, 1 refused, 2 a usage error. */
    public static int run(String[] args, PrintStream out, PrintStream err) throws Exception {
        if (args.length < 2) {
            usage(err);
            return 2;
        }
        List<String> pos = new ArrayList<>();
        java.util.Map<String, String> opts = new java.util.HashMap<>();
        for (int i = 2; i < args.length; i++) {
            String s = args[i];
            switch (s) {
                case "--move", "--owner", "--last" -> opts.put(s, "");
                case "--default-online-limit", "--accounts-need-login", "--create-burst", "--create-refill-seconds", "--hours" -> {
                    if (i + 1 >= args.length) {
                        err.println(s + " needs a value");
                        return 2;
                    }
                    opts.put(s, args[++i]);
                }
                default -> {
                    if (s.startsWith("--")) {
                        err.println("no option " + s);
                        usage(err);
                        return 2;
                    }
                    pos.add(s);
                }
            }
        }
        String command = args[1];
        // A minted session's cookie, printed once the tools are closed: the last line of standard output, after anything
        // the database's pool logs there.
        String minted = null;
        try (Operator op = Operator.open(Path.of(args[0]), Path.of(System.getProperty("java.io.tmpdir")))) {
            Users users = op.accounts().users();
            try {
                switch (command) {
                    case "show" -> {
                        need(pos, 1);
                        print(out, users.user(user(users, pos.get(0))));
                    }
                    case "new" -> {
                        need(pos, 1);
                        out.println("made user #" + users.create(pos.get(0)));
                    }
                    case "link" -> {
                        need(pos, 3);
                        long u = user(users, pos.get(0));
                        users.link(null, u, pos.get(1), pos.get(2), opts.containsKey("--move"));
                        out.println("linked " + pos.get(1) + " " + pos.get(2) + " to user #" + u + ": it signs in to the website as them");
                    }
                    case "unlink" -> {
                        need(pos, 2);
                        long u = user(users, pos.get(0));
                        users.unlink(null, u, pos.get(1));
                        out.println("unlinked user #" + u + "'s " + pos.get(1) + " login, and ended the sessions it started");
                    }
                    case "group" -> {
                        need(pos, 2);
                        long u = user(users, pos.get(0));
                        int before = users.setRank(u, pos.get(1), opts.containsKey("--owner"));
                        int after = Accounts.group(pos.get(1));
                        out.println("set user #" + u + " to group " + after + " (" + groupName(after) + ") from " + before
                                + ", in every realm and every account of theirs");
                    }
                    case "online-limit" -> {
                        need(pos, 2);
                        long u = user(users, pos.get(0));
                        Integer n = pos.get(1).equals("default") ? null : Integer.valueOf(pos.get(1));
                        users.setOnlineLimit(null, u, n);
                        out.println("user #" + u + " may have " + (n == null ? "the default number of" : n)
                                + " characters logged in at once, over every realm");
                    }
                    case "give" -> {
                        need(pos, 2);
                        long u = user(users, pos.get(1));
                        users.give(pos.get(0), u, opts.containsKey("--last"));
                        out.println("gave " + pos.get(0) + " to user #" + u + ": it logs in with their game password from now on");
                    }
                    case "delete-user" -> {
                        need(pos, 1);
                        long u = user(users, pos.get(0));
                        users.delete(u);
                        out.println("deleted user #" + u + " with their logins, website sessions and session tokens; staff rows show"
                                + " them as deleted");
                    }
                    case "policy" -> {
                        need(pos, 0);
                        String need = opts.get("--accounts-need-login");
                        if (need != null && !need.equals("true") && !need.equals("false")) {
                            throw new Usage("--accounts-need-login is true or false");
                        }
                        Integer n = number(opts.get("--default-online-limit"));
                        Integer burst = number(opts.get("--create-burst"));
                        Integer refill = number(opts.get("--create-refill-seconds"));
                        Users.Policy p = n == null && need == null && burst == null && refill == null ? users.policy()
                                : users.setPolicy(n, need == null ? null : Boolean.valueOf(need), burst, refill);
                        out.println("default online limit " + p.defaultOnlineLimit() + " characters per realm; making an account on the"
                                + " website " + (p.accountsNeedLogin() ? "needs" : "does not need") + " a linked login, "
                                + p.createBurst() + " at once, then one every " + p.createRefillSeconds() + " s");
                    }
                    case "session" -> {
                        need(pos, 1);
                        long u = user(users, pos.get(0));
                        Integer hours = number(opts.get("--hours"));
                        java.time.Duration lifetime = hours == null ? Accounts.OPERATOR_SESSION : java.time.Duration.ofHours(hours);
                        Accounts.MapSession m = op.accounts().operatorSession(u, lifetime);
                        minted = m.token();
                        err.println("a website session of user #" + u + ", the operator's, until " + Instant.ofEpochMilli(m.expiresMs())
                                + ": the last line of standard output is its session cookie's value (the website's map.session_cookie)");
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
        if (minted != null) {
            out.println(minted);
            out.flush();
        }
        return 0;
    }

    private static Integer number(String s) {
        return s == null ? null : Integer.valueOf(s);
    }

    private static long user(Users users, String ref) {
        Long u = users.resolve(ref);
        if (u == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user " + ref
                    + " (#<id>, handle:<handle>, <provider>:<subject>, account:<name>, label:<label>)");
        }
        return u;
    }

    private static String groupName(int group) {
        return fastrsc.backbone.importer.ImportPolicy.GROUPS.getOrDefault(group, "unknown");
    }

    private static void print(PrintStream out, Users.User u) {
        out.println("user #" + u.id() + " " + u.label() + ", made " + Instant.ofEpochMilli(u.createdMs()));
        out.println("  group " + u.rank() + " (" + u.groupName() + ")" + (u.bannedUntil() != 0 ? ", banned " + until(u.bannedUntil()) : "")
                + (u.muteExpires() != 0 ? ", muted " + until(u.muteExpires()) : ""));
        out.println("  online " + (u.onlineLimit().online().isEmpty() ? "0" : u.onlineLimit().online().entrySet().stream()
                .map(e -> e.getKey() + " " + e.getValue()).collect(Collectors.joining(", ")))
                + " of " + u.onlineLimit().limit() + " per realm"
                + (u.onlineLimit().override() == null ? " (the default)" : " (set for them)") + ", " + u.accounts().size()
                + " accounts, the next on the website " + (u.nextCreateMs() == 0 ? "now" : Instant.ofEpochMilli(u.nextCreateMs()).toString()));
        for (Users.Login l : u.logins()) {
            out.println("  login " + l.provider() + " " + l.subject() + (l.username().isEmpty() ? "" : " (" + l.username()
                    + (l.displayName().isEmpty() ? "" : ", " + l.displayName()) + ")") + ", linked " + Instant.ofEpochMilli(l.linkedMs())
                    + ", last used " + (l.lastUsedMs() == 0 ? "never" : Instant.ofEpochMilli(l.lastUsedMs()).toString()));
        }
        if (u.logins().isEmpty()) {
            out.println("  no login: signs in to the website with no provider");
        }
        for (Users.OwnedAccount a : u.accounts()) {
            out.println("  account " + a.name() + " (identity " + a.id() + ")" + (a.characters().isEmpty() ? ", no character yet" : ""));
            for (Users.Character c : a.characters()) {
                out.println("    " + c.realm() + ": total level " + c.totalLevel() + (c.online() == null ? ", offline"
                        : ", online on world " + c.online().world()));
            }
        }
    }

    private static String until(long until) {
        return until == -1 ? "for good" : "until " + Instant.ofEpochMilli(until);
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

    private static void usage(PrintStream err) {
        err.println("UsersCli <config.properties> show <user>");
        err.println("UsersCli <config.properties> new <label>");
        err.println("UsersCli <config.properties> link <user> <provider> <subject> [--move]");
        err.println("UsersCli <config.properties> unlink <user> <provider>");
        err.println("UsersCli <config.properties> group <user> <group id or name> [--owner]");
        err.println("UsersCli <config.properties> online-limit <user> <characters per realm, or default>");
        err.println("UsersCli <config.properties> give <account> <user> [--last]");
        err.println("UsersCli <config.properties> delete-user <user>");
        err.println("UsersCli <config.properties> policy [--default-online-limit <n>] [--accounts-need-login true|false]"
                + " [--create-burst <n>] [--create-refill-seconds <n>]");
        err.println("UsersCli <config.properties> session <user> [--hours <1 to 24>]");
        err.println("  a user: #<id>, handle:<handle>, <provider>:<subject> (discord:<Discord user id>), account:<name>, label:<label>"
                + " or a bare name");
    }
}
