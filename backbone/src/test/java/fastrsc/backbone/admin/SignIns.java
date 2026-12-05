package fastrsc.backbone.admin;

import java.util.Objects;

/**
 * A website session of an account's user, started as the website's sign-in starts one: the user's Discord login proved,
 * linked by the operator first when the user has none (its subject {@code account-<name>}), its display name the
 * account's, which the session is then shown by.
 */
final class SignIns {

    private SignIns() {}

    static Accounts.MapSession of(Accounts accounts, String account, String peer, String userAgent, Accounts.MapPolicy policy) {
        Users users = accounts.users();
        long user = Objects.requireNonNull(users.resolve("account:" + account), "no account " + account);
        String subject = users.user(user).logins().stream().filter(l -> l.provider().equals("discord")).map(Users.Login::subject)
                .findFirst().orElse(null);
        if (subject == null) {
            subject = "account-" + account.toLowerCase(java.util.Locale.ROOT);
            users.link(null, user, "discord", subject, false);
        }
        Users.SignedIn in = Objects.requireNonNull(users.signIn(new Users.Proved("discord", subject, account, account, ""), false));
        return accounts.userLogin(in.user(), in.login(), peer, userAgent, policy);
    }
}
