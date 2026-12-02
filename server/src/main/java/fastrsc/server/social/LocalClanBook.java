package fastrsc.server.social;

import fastrsc.server.persist.ClanTables;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;

/**
 * The clans of one world in one JVM, upstream's own scope: every op applied at once, nobody elsewhere. With a world's
 * own {@link ClanTables} the clans load from them at boot and each change is written as upstream's {@code Clan} and
 * {@code ClanManager} write it, a settings change only at the shutdown's save; without, they are kept in memory for the
 * world's life. A deployment's book persists them in its own record.
 */
public final class LocalClanBook implements ClanBook {

    private final ClanState state = new ClanState();
    private final ClanTables tables;
    private final Consumer<String> log;

    /** Clans in memory only. */
    public LocalClanBook() {
        this.tables = null;
        this.log = line -> {};
    }

    /** The clans in {@code tables}, loaded now ({@code loadClans}, ClanManager.java:58-64, :121-157), and kept there. */
    public LocalClanBook(ClanTables tables, Consumer<String> log) {
        this.tables = tables;
        this.log = log;
        ClanTables.Loaded loaded = tables.loadClans().join();
        for (ClanTables.ClanRow r : loaded.clans()) {
            ClanState.Clan c = new ClanState.Clan(r.id(), r.name(), r.tag());
            for (ClanTables.MemberRow m : r.members()) {
                ClanState.Member member = new ClanState.Member(m.username(), m.rank(), m.kills(), m.deaths());
                c.members.add(member);
                // Each leader-ranked member is made the leader in turn: the last one leads (ClanManager.java:144-146).
                if (m.rank() == ClanState.LEADER) {
                    c.leader = member;
                }
            }
            c.settings[0] = r.kickSetting();
            c.settings[1] = r.inviteSetting();
            c.settings[2] = r.allowSearchJoin();
            c.points = r.clanPoints();
            state.load(c);
        }
        state.nextId(Math.max(state.nextId(), loaded.nextId()));
    }

    @Override
    public ClanState state() {
        return state;
    }

    @Override
    public ClanState.Effect submit(ClanOp op) {
        ClanState.Effect e = state.apply(op, op.clan());
        if (tables != null) {
            write(e);
        }
        return e;
    }

    /**
     * What upstream writes for each change: a create's clan and leader (InterfaceOptionHandler.java:399, ClanManager.java:
     * 48-51); the whole clan after a join and a leave that leaves members, and after the lead is passed (Clan.java:45-47,
     * :68-75, :94-100); the clan gone with its last member (Clan.java:76-77); a rank alone otherwise (Clan.java:108-109).
     * Settings and chat write nothing.
     */
    private void write(ClanState.Effect e) {
        ClanState.Clan c = e.clan();
        switch (e.op()) {
            case ClanOp.Create cr -> logged("creating clan " + cr.name(), tables.createClan(ClanTables.ClanRow.of(c)));
            case ClanOp.Join j -> logged("saving clan " + c.name, tables.saveClan(ClanTables.ClanRow.of(c)));
            case ClanOp.Leave l -> {
                if (e.deleted()) {
                    logged("deleting clan " + c.name, tables.deleteClan(c.id));
                } else {
                    logged("saving clan " + c.name, tables.saveClan(ClanTables.ClanRow.of(c)));
                }
            }
            case ClanOp.Rank r -> {
                if (r.rank() == ClanState.LEADER) {
                    logged("saving clan " + c.name, tables.saveClan(ClanTables.ClanRow.of(c)));
                } else {
                    String username = c.member(r.username()).username;
                    logged("updating the rank of " + username, tables.updateRank(username, r.rank()));
                }
            }
            case ClanOp.Settings _, ClanOp.Chat _ -> {}
        }
    }

    /** Upstream logs a failed write and goes on (ClanManager.java:178-181, :209-212, :237-240, :250-253). */
    private void logged(String what, CompletableFuture<Void> write) {
        write.whenComplete((v, t) -> {
            if (t != null) {
                log.accept("clans: failed " + what + ": " + t);
            }
        });
    }

    /** {@code saveClans} at the shutdown: every clan in the list's order (World.java:439-443, ClanManager.java:106-110). */
    @Override
    public void shutdown() {
        if (tables == null) {
            return;
        }
        for (ClanState.Clan c : state.clans()) {
            logged("saving clan " + c.name, tables.saveClan(ClanTables.ClanRow.of(c)));
        }
    }

    @Override
    public boolean onlineElsewhere(String username) {
        return false;
    }

    @Override
    public boolean invite(String inviter, int inviterGroup, String invited) {
        return false;
    }

    @Override
    public void note(String to, Note line) {}

    @Override
    public void listener(Listener l) {}
}
