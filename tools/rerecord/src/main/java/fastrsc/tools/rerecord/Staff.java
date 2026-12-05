package fastrsc.tools.rerecord;

import static fastrsc.tools.rerecord.Scenarios.CHAT;
import static fastrsc.tools.rerecord.Scenarios.LOGOUT;

import fastrsc.tools.rerecord.Hostile.Client;
import fastrsc.tools.rerecord.Hostile.Driver;

/**
 * The staff tools {@link Hostile} records: moderation commands on players online and offline, and the update countdown,
 * by staff of upstream's groups (Group.java:8-16: 1 admin, 2 super moderator, 3 moderator, 8 player moderator) on
 * ordinary players. Every recording client connects from 127.0.0.1, which an IP ban or mute of a player refuses
 * (RSCPacketFilter.java:383-398), so those name literal addresses; none is banned for good, which would write the data
 * root's {@code ipbans.txt}.
 */
final class Staff {

    private Staff() {}

    static final int ADMIN = 1;
    static final int SUPER_MOD = 2;
    static final int MOD = 3;
    static final int PLAYER_MOD = 8;

    private static final String AT_SPAWN = "\"tp\":[122,647]";
    private static final String NEAR_SPAWN = "\"tp\":[124,648]";
    /** A line of chat as the custom client sends it: any bytes, which the server decodes and filters. */
    private static final byte[] LINE = {4, 'h', 'e', 'l', 'l'};

    /** Off for a while, so the next login of the name reads the account's rows. */
    private static void logout(Driver d, Client c) {
        c.send(LOGOUT, new byte[0]);
        d.tick(4);
        c.close();
        d.tick(2);
    }

    /** A command and its tick: the server takes one command a player a tick. */
    private static void cmd(Driver d, Client c, String command) {
        c.command(command);
        d.tick();
    }

    /**
     * {@code ::kick} of a user and of a higher rank, which upstream lets through (Moderator.java:1034-1045, its check
     * commented out), {@code ::stayin} (the issuer's own logouts, Moderator.java:78-79) before a logout, {@code ::jail} and
     * {@code ::release} of a player online.
     */
    static void kickJail(Driver d) {
        Client mod = d.loginAs("hsmod", AT_SPAWN, MOD);
        Client admin = d.loginAs("hsadmin", AT_SPAWN, ADMIN);
        Client user = d.login("hsuser", NEAR_SPAWN);
        cmd(d, mod, "kick");
        cmd(d, mod, "kick nobody here");
        cmd(d, mod, "kick hsadmin");
        d.tick(3);
        admin = d.alive(admin);
        cmd(d, mod, "kick hsuser");
        d.tick(3);
        user = d.alive(user);
        cmd(d, admin, "stayin");
        admin.send(LOGOUT, new byte[0]);
        d.tick(3);
        System.out.println("STAYED IN " + d.online("hsadmin"));
        admin = d.alive(admin);
        cmd(d, admin, "stayin");
        cmd(d, mod, "jail hsuser");
        d.tick(2);
        cmd(d, mod, "jail hsuser");
        cmd(d, mod, "release hsuser");
        d.tick(2);
        cmd(d, mod, "release hsuser");
        cmd(d, mod, "jail hsadmin");
        cmd(d, mod, "release nobody");
        user.send(LOGOUT, new byte[0]);
        d.tick(4);
    }

    /** {@code ::ban} of a player online (kicked), the login it refuses, {@code ::unban}, and the login let in again. */
    static void ban(Driver d) {
        Client mod = d.loginAs("hbmod", AT_SPAWN, MOD);
        Client admin = d.loginAs("hbadmin", AT_SPAWN, ADMIN);
        Client user = d.login("hbuser", NEAR_SPAWN);
        Client other = d.login("hbother", NEAR_SPAWN);
        logout(d, other);
        cmd(d, mod, "ban");
        cmd(d, mod, "ban hbmod");
        cmd(d, mod, "ban hbadmin 5");
        cmd(d, mod, "ban hbuser 30");
        d.tick(3);
        System.out.println("BANNED " + user.ended);
        d.attempt("hbuser");
        cmd(d, mod, "unban hbuser");
        d.tick();
        user = d.alive(user);
        cmd(d, admin, "ban hbother -1");
        d.tick();
        d.attempt("hbother");
        cmd(d, admin, "unban hbother");
        d.tick();
        d.login("hbother", NEAR_SPAWN);
        cmd(d, admin, "ban hbuser x");
        d.tick();
    }

    /**
     * Mutes: a moderator's of a player online, its chat refused and lifted; a global mute; an offline player's mute
     * written to its row, read back by the force check, raised and lifted; a player moderator's limits.
     */
    static void mute(Driver d) {
        Client mod = d.loginAs("hmmod", AT_SPAWN, MOD);
        Client pmod = d.loginAs("hmpmod", AT_SPAWN, PLAYER_MOD);
        Client user = d.login("hmuser", NEAR_SPAWN);
        Client off = d.login("hmoff", NEAR_SPAWN);
        logout(d, off);
        cmd(d, mod, "mute hmuser 10");
        user.send(CHAT, LINE);
        d.tick(2);
        cmd(d, mod, "mute hmuser 5");
        cmd(d, mod, "unmute hmuser");
        user.send(CHAT, LINE);
        d.tick(2);
        cmd(d, mod, "gmute hmuser 20");
        cmd(d, mod, "ungmute hmuser");
        cmd(d, mod, "mute hmoff 15");
        cmd(d, mod, "mute hmoff 5");
        cmd(d, mod, "mute hmoff 30 false reason f");
        cmd(d, mod, "gmute hmoff 60");
        cmd(d, mod, "unmute hmoff");
        cmd(d, mod, "mute nobody 5");
        cmd(d, pmod, "mute hmuser -1");
        cmd(d, pmod, "mute hmuser 20000");
        cmd(d, pmod, "mute hmuser 30");
        cmd(d, pmod, "mute hmmod 30");
        cmd(d, pmod, "check hmoff");
        d.tick(2);
        logout(d, user);
        d.login("hmuser", NEAR_SPAWN);
        d.tick(2);
    }

    /** IP bans and mutes by a super moderator: refused for a localhost player, timed ones of literal addresses listed. */
    static void ip(Driver d) {
        Client smod = d.loginAs("hismod", AT_SPAWN, SUPER_MOD);
        Client admin = d.loginAs("hiadmin", AT_SPAWN, ADMIN);
        Client user = d.login("hiuser", NEAR_SPAWN);
        cmd(d, smod, "ipban");
        cmd(d, smod, "ipban hiuser 30");
        cmd(d, smod, "ipban 10.9.8.7 30");
        cmd(d, smod, "ipban 10.9.8.6 2000");
        cmd(d, admin, "viewipban 10.9.8.7");
        cmd(d, admin, "viewipban 10.1.1.1");
        cmd(d, admin, "viewipbanslist");
        cmd(d, smod, "ipmute");
        cmd(d, smod, "ipmute hiuser 30");
        cmd(d, smod, "ipmute 10.9.8.7 30");
        cmd(d, smod, "ipmute 10.9.8.5 2000");
        cmd(d, admin, "viewipmute 10.9.8.7");
        cmd(d, admin, "viewipmuteslist");
        user.send(CHAT, LINE);
        d.tick(2);
        cmd(d, admin, "clearipmutes");
        cmd(d, admin, "clearipbans");
        cmd(d, admin, "viewipbanslist");
        d.tick();
    }

    /**
     * {@code ::setgroup} up and down and refused, {@code ::rename} of a player online, done at its logout, then its login
     * by the new name.
     */
    static void renameGroup(Driver d) {
        Client admin = d.loginAs("hradmin", AT_SPAWN, ADMIN);
        Client mod = d.loginAs("hrmod", AT_SPAWN, MOD);
        Client user = d.login("hruser", NEAR_SPAWN);
        cmd(d, admin, "setgroup hruser 8");
        cmd(d, user, "check hradmin");
        cmd(d, admin, "setgroup hruser 10");
        cmd(d, mod, "setgroup hruser 3");
        cmd(d, admin, "setgroup hradmin 10");
        cmd(d, admin, "setgroup nobody 3");
        cmd(d, admin, "setgroup hruser 99");
        cmd(d, admin, "rename hruser hrrenamed no testing");
        d.tick();
        logout(d, user);
        d.tick(2);
        Client renamed = d.login("hrrenamed", NEAR_SPAWN);
        cmd(d, admin, "check hrrenamed");
        cmd(d, admin, "check hruser");
        d.tick();
        renamed.send(LOGOUT, new byte[0]);
        d.tick(2);
    }

    /**
     * {@code ::update}'s countdown on every client to its end, a second countdown refused while one runs, a login inside
     * its last 30 seconds (let in: 127.0.0.1 is an admin host, LoginRequest.java:202-205) and one after it (refused).
     */
    static void update(Driver d) {
        Client admin = d.loginAs("huadmin", AT_SPAWN, ADMIN);
        Client user = d.login("huuser", NEAR_SPAWN);
        Client late = d.login("hulate", NEAR_SPAWN);
        logout(d, late);
        cmd(d, admin, "update 30 a short test");
        d.tick(4);
        cmd(d, admin, "shutdown 60");
        cmd(d, admin, "restart 60");
        d.tick(4);
        d.attempt("hulate");
        user.send(CHAT, LINE);
        d.tick(80);
        d.attempt("hulate");
        d.tick(5);
        System.out.println("USER STILL IN " + d.online("huuser"));
    }

    /** {@code ::restart}'s countdown, at its minimum of 30 seconds, to its end on either world's tick. */
    static void restart(Driver d) {
        Client admin = d.loginAs("hxadmin", AT_SPAWN, ADMIN);
        d.login("hxuser", NEAR_SPAWN);
        cmd(d, admin, "restart 5");
        d.tick(80);
        d.attempt("hxlate");
        d.tick(2);
    }
}
