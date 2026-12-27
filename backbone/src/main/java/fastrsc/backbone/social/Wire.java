package fastrsc.backbone.social;

import fastrsc.backbone.bus.Message;
import fastrsc.server.social.Notice;
import fastrsc.server.social.StaffOrder;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** What the backbone's messages carry on the bus, and how each is written: all data, so it can cross a process. */
public final class Wire {

    /** A player's presence, keyed by its username hash at its session's epoch; retired at logout. */
    public static final int PRESENCE = 1;
    /** A notice for every world's players. */
    public static final int NOTICE_ALL = 2;
    /** A notice for one player, sent to the world it is on. */
    public static final int NOTICE_ONE = 3;
    /** An account made, or its group changed in a realm. */
    public static final int ACCOUNT = 4;
    /** A clan op with the deployment's verdict on it, to every clan world, the sender too. */
    public static final int CLAN = 5;
    /** A clan invitation, to the world the invited player is on. */
    public static final int CLAN_INVITE = 6;
    /** A line for one player from a clan world, to the world that player is on. */
    public static final int CLAN_NOTE = 7;
    /** A staff order, to every other world: those of its realm apply it. */
    public static final int STAFF = 8;
    /** A realm's auction house rows, or a sale's lines for its seller (docs/auction-house.md §3). */
    public static final int AUCTION = 9;
    /**
     * A website session ended or its scope changed, for every JVM's map links (docs/2026-11-24-world-map.md §7.2).
     * A deliberate deviation (design §2, D-map-link).
     */
    public static final int MAP_SESSION = 10;
    /**
     * A direct login of a character another world holds for a map login, to that world: its player logged out if a map
     * control plays it (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
     */
    public static final int MAP_YIELD = 11;
    /**
     * A change one session made to its name's friends, ignores or privacy, to every world, the sender too: the name's hash
     * first, so a login reads the name's changes since its stored ones from the bus's table; then the number of the
     * sender's session that made it, and the change as a notice for the name carries it. Its place on the bus orders it
     * among the name's changes. A deliberate deviation (design §2, D-socials-every-realm).
     */
    public static final int SOCIALS = 15;

    private Wire() {}

    /**
     * A player online on another world, as its world replicates it: what {@link fastrsc.server.social.Peer} reads, its
     * friends' and ignores' hashes sorted, whether its world has clans (where it shows online to its clan), and its
     * world's realm, in which its session's epoch counts: a name is online once in each realm.
     */
    public record Presence(long hash, long epoch, int world, long instance, String worldName, String username, String formerName,
            int blockPrivate, boolean mod, boolean elevated, int icon, int index, long[] friends, long[] ignores, boolean clans,
            int realm) {

        boolean sameAs(Presence o) {
            return o != null && hash == o.hash && epoch == o.epoch && blockPrivate == o.blockPrivate && mod == o.mod
                    && elevated == o.elevated && icon == o.icon && index == o.index && username.equals(o.username)
                    && formerName.equals(o.formerName) && Arrays.equals(friends, o.friends) && Arrays.equals(ignores, o.ignores)
                    && clans == o.clans;
        }
    }

    /** A clan op as the deployment's record decided it. */
    public record ClanMessage(fastrsc.server.social.ClanOp op, boolean accepted, int clan, int version) {}

    /** {@link fastrsc.server.social.ClanBook#invite}'s invitation. */
    public record ClanInvite(String inviter, int inviterGroup, String invited) {}

    /** {@link fastrsc.server.social.ClanBook#note}'s line. */
    public record ClanNote(String to, int kind, String text) {}

    public static byte[] clan(ClanMessage c) {
        return write(out -> {
            switch (c.op) {
                case fastrsc.server.social.ClanOp.Create o -> {
                    out.writeByte(0);
                    out.writeInt(o.clan());
                    out.writeUTF(o.name());
                    out.writeUTF(o.tag());
                    out.writeUTF(o.leader());
                }
                case fastrsc.server.social.ClanOp.Join o -> {
                    out.writeByte(1);
                    out.writeInt(o.clan());
                    out.writeUTF(o.username());
                    out.writeInt(o.group());
                }
                case fastrsc.server.social.ClanOp.Leave o -> {
                    out.writeByte(2);
                    out.writeInt(o.clan());
                    out.writeUTF(o.username());
                }
                case fastrsc.server.social.ClanOp.Rank o -> {
                    out.writeByte(3);
                    out.writeInt(o.clan());
                    out.writeUTF(o.actor());
                    out.writeUTF(o.username());
                    out.writeInt(o.rank());
                }
                case fastrsc.server.social.ClanOp.Settings o -> {
                    out.writeByte(4);
                    out.writeInt(o.clan());
                    out.writeUTF(o.actor());
                    out.writeInt(o.setting());
                    out.writeInt(o.state());
                }
                case fastrsc.server.social.ClanOp.Chat o -> {
                    out.writeByte(5);
                    out.writeInt(o.clan());
                    out.writeUTF(o.from());
                    out.writeInt(o.fromGroup());
                    out.writeUTF(o.text());
                }
            }
            out.writeBoolean(c.accepted);
            out.writeInt(c.clan);
            out.writeInt(c.version);
            // After every field an older jar reads, which passes over what follows.
            switch (c.op) {
                case fastrsc.server.social.ClanOp.Join o -> out.writeInt(o.preferredIcon());
                case fastrsc.server.social.ClanOp.Chat o -> out.writeInt(o.fromPreferredIcon());
                default -> {}
            }
        });
    }

    public static ClanMessage clan(byte[] b) {
        return read(b, in -> {
            fastrsc.server.social.ClanOp op = switch (in.readByte()) {
                case 0 -> new fastrsc.server.social.ClanOp.Create(in.readInt(), in.readUTF(), in.readUTF(), in.readUTF());
                case 1 -> new fastrsc.server.social.ClanOp.Join(in.readInt(), in.readUTF(), in.readInt(), -1);
                case 2 -> new fastrsc.server.social.ClanOp.Leave(in.readInt(), in.readUTF());
                case 3 -> new fastrsc.server.social.ClanOp.Rank(in.readInt(), in.readUTF(), in.readUTF(), in.readInt());
                case 4 -> new fastrsc.server.social.ClanOp.Settings(in.readInt(), in.readUTF(), in.readInt(), in.readInt());
                case 5 -> new fastrsc.server.social.ClanOp.Chat(in.readInt(), in.readUTF(), in.readInt(), -1, in.readUTF());
                default -> throw new IllegalArgumentException("not a clan op");
            };
            boolean accepted = in.readBoolean();
            int clan = in.readInt();
            int version = in.readInt();
            // A join's or a line's chosen icon follows; an older jar's has none.
            if (in.available() > 0) {
                int icon = in.readInt();
                op = switch (op) {
                    case fastrsc.server.social.ClanOp.Join o ->
                            new fastrsc.server.social.ClanOp.Join(o.clan(), o.username(), o.group(), icon);
                    case fastrsc.server.social.ClanOp.Chat o ->
                            new fastrsc.server.social.ClanOp.Chat(o.clan(), o.from(), o.fromGroup(), icon, o.text());
                    default -> op;
                };
            }
            return new ClanMessage(op, accepted, clan, version);
        });
    }

    public static byte[] clanInvite(ClanInvite i) {
        return write(out -> {
            out.writeUTF(i.inviter);
            out.writeInt(i.inviterGroup);
            out.writeUTF(i.invited);
        });
    }

    public static ClanInvite clanInvite(byte[] b) {
        return read(b, in -> new ClanInvite(in.readUTF(), in.readInt(), in.readUTF()));
    }

    public static byte[] clanNote(ClanNote n) {
        return write(out -> {
            out.writeUTF(n.to);
            out.writeByte(n.kind);
            out.writeUTF(n.text);
        });
    }

    public static ClanNote clanNote(byte[] b) {
        return read(b, in -> new ClanNote(in.readUTF(), in.readByte(), in.readUTF()));
    }

    /**
     * A staff order and the realm whose worlds it is for, "" for every realm's: a deployment-wide ban, and a rename,
     * whose name is the identity's in every realm.
     */
    public record Staff(String realm, StaffOrder order) {}

    public static byte[] staff(Staff s) {
        return write(out -> {
            out.writeUTF(s.realm);
            switch (s.order) {
                case StaffOrder.CharacterMade m -> {
                    out.writeByte(2);
                    out.writeLong(m.id());
                    out.writeUTF(m.username());
                    out.writeInt(m.groupId());
                    string(out, m.loginIp());
                    string(out, m.creationIp());
                    out.writeLong(m.loginDate());
                    out.writeInt(m.totalLevel());
                }
                case StaffOrder.IpSanctioned i -> {
                    out.writeByte(4);
                    out.writeBoolean(i.mute());
                    out.writeUTF(i.host());
                    out.writeLong(i.until());
                    out.writeByte(i.list().ordinal());
                    out.writeLong(i.version());
                    out.writeInt(i.world());
                }
                case StaffOrder.IpSanctionsCleared c -> {
                    out.writeByte(5);
                    out.writeBoolean(c.mute());
                    out.writeLong(c.version());
                }
                case StaffOrder.IpSanctionsReloaded r -> {
                    out.writeByte(6);
                    out.writeBoolean(r.mute());
                    out.writeLong(r.version());
                }
                case StaffOrder.AccountChanged a -> {
                    out.writeByte(7);
                    fastrsc.server.persist.CharacterStore.AccountState st = a.state();
                    out.writeLong(st.id());
                    out.writeUTF(st.username());
                    out.writeUTF(st.formerName());
                    out.writeInt(st.rank());
                    out.writeLong(st.version());
                    out.writeLong(st.banned());
                    flags(out, st.flags());
                    string(out, a.previousName());
                    // A kick's world and epoch where an older jar reads them: a session read for anything else is
                    // after them, which it does not read.
                    out.writeInt(a.kick() ? a.heldWorld() : 0);
                    out.writeLong(a.kick() ? a.heldEpoch() : 0);
                    out.writeInt(a.heldWorld());
                    out.writeLong(a.heldEpoch());
                    out.writeInt(a.world());
                    lines(out, a.lines());
                    out.writeBoolean(a.unregisterLater());
                    out.writeBoolean(a.logOut());
                    out.writeShort(a.alsoKicked().size());
                    for (StaffOrder.Held h : a.alsoKicked()) {
                        out.writeInt(h.world());
                        out.writeLong(h.epoch());
                    }
                }
                case StaffOrder.RenameParked p -> {
                    out.writeByte(8);
                    fastrsc.server.persist.CharacterStore.Rename r = p.rename();
                    out.writeLong(r.characterId());
                    out.writeUTF(r.oldName());
                    out.writeUTF(r.newName());
                    out.writeUTF(r.formerName());
                    out.writeLong(r.formerHash());
                    out.writeInt(r.changeType());
                    out.writeLong(r.timeSec());
                    string(out, r.whoChanged());
                    string(out, r.reason());
                    out.writeInt(p.heldWorld());
                    out.writeLong(p.heldEpoch());
                    lines(out, p.lines());
                    out.writeUTF(p.issuer());
                }
                case StaffOrder.Told t -> {
                    out.writeByte(9);
                    out.writeUTF(t.username());
                    lines(out, t.lines());
                }
                case StaffOrder.FilterWordsChanged f -> {
                    out.writeByte(10);
                    out.writeByte(f.kind().ordinal());
                    lines(out, f.removed());
                    lines(out, f.added());
                    out.writeLong(f.version());
                    out.writeInt(f.world());
                }
                case StaffOrder.CharacterEdit e -> {
                    out.writeByte(11);
                    out.writeUTF(e.requestId());
                    out.writeInt(e.attempt());
                    out.writeInt(e.world());
                    out.writeLong(e.epoch());
                    out.writeLong(e.characterId());
                    out.writeUTF(e.username());
                    out.writeUTF(e.issuerName());
                    out.writeInt(e.issuerGroup());
                    out.writeBoolean(e.own());
                    e.edit().write(out);
                }
                case StaffOrder.AuctionDelete d -> {
                    out.writeByte(12);
                    out.writeUTF(d.requestId());
                    out.writeInt(d.world());
                    out.writeUTF(d.issuerName());
                    out.writeInt(d.issuerGroup());
                    out.writeInt(d.auction());
                    out.writeInt(d.version());
                }
            }
        });
    }

    public static Staff staff(byte[] b) {
        return read(b, in -> {
            String realm = in.readUTF();
            return new Staff(realm, switch (in.readByte()) {
                // Its realm is the envelope's.
                case 2 -> new StaffOrder.CharacterMade(in.readLong(), in.readUTF(), in.readInt(), string(in), string(in), in.readLong(),
                        in.readInt(), realm);
                // An older jar's IP orders end before the version and the world: none, applied as they come.
                case 4 -> new StaffOrder.IpSanctioned(in.readBoolean(), in.readUTF(), in.readLong(), StaffOrder.Listed.values()[in.readByte()],
                        in.available() > 0 ? in.readLong() : 0, in.available() > 0 ? in.readInt() : 0);
                case 5 -> new StaffOrder.IpSanctionsCleared(in.readBoolean(), in.available() > 0 ? in.readLong() : 0);
                case 6 -> new StaffOrder.IpSanctionsReloaded(in.readBoolean(), in.available() > 0 ? in.readLong() : 0);
                case 7 -> {
                    long id = in.readLong();
                    String username = in.readUTF();
                    String formerName = in.readUTF();
                    int rank = in.readInt();
                    long version = in.readLong();
                    long banned = in.readLong();
                    fastrsc.server.persist.CharacterStore.AccountState state = new fastrsc.server.persist.CharacterStore.AccountState(id,
                            username, formerName, rank, version, banned, flags(in));
                    String previous = string(in);
                    int kickWorld = in.readInt();
                    long kickEpoch = in.readLong();
                    if (in.available() == 0) {
                        // An older jar's: a session read only for a kick, no lines, its world unknown.
                        yield new StaffOrder.AccountChanged(state, previous, kickWorld, kickEpoch, kickWorld != 0, List.of(), -1, false);
                    }
                    int heldWorld = in.readInt();
                    long heldEpoch = in.readLong();
                    int world = in.readInt();
                    List<String> lines = lines(in);
                    // A jar from before the later unregister: none.
                    boolean later = in.available() > 0 && in.readBoolean();
                    // A jar from before the self-service logout: a kick.
                    boolean logOut = in.available() > 0 && in.readBoolean();
                    List<StaffOrder.Held> alsoKicked = new java.util.ArrayList<>();
                    for (int n = in.available() > 0 ? in.readShort() : 0; n > 0; n--) {
                        alsoKicked.add(new StaffOrder.Held(in.readInt(), in.readLong()));
                    }
                    yield new StaffOrder.AccountChanged(state, previous, heldWorld, heldEpoch, kickWorld != 0, lines, world, later, logOut,
                            List.copyOf(alsoKicked));
                }
                case 8 -> {
                    fastrsc.server.persist.CharacterStore.Rename r = new fastrsc.server.persist.CharacterStore.Rename(in.readLong(),
                            in.readUTF(), in.readUTF(), in.readUTF(), in.readLong(), in.readInt(), in.readLong(), string(in), string(in));
                    int held = in.readInt();
                    long epoch = in.readLong();
                    List<String> lines = lines(in);
                    // An older jar's: no issuer, who is told nothing.
                    yield new StaffOrder.RenameParked(r, held, epoch, lines, in.available() > 0 ? in.readUTF() : "");
                }
                case 9 -> new StaffOrder.Told(in.readUTF(), lines(in));
                case 10 -> {
                    int kind = in.readByte();
                    if (kind < 0 || kind >= fastrsc.server.player.WordFilter.Kind.values().length) {
                        throw new IllegalArgumentException("not a word list");
                    }
                    yield new StaffOrder.FilterWordsChanged(fastrsc.server.player.WordFilter.Kind.values()[kind], lines(in), lines(in),
                            in.readLong(), in.readInt());
                }
                case 11 -> new StaffOrder.CharacterEdit(in.readUTF(), in.readInt(), in.readInt(), in.readLong(), in.readLong(), in.readUTF(),
                        in.readUTF(), in.readInt(), in.readBoolean(), fastrsc.server.staff.StaffEdit.read(in));
                case 12 -> new StaffOrder.AuctionDelete(in.readUTF(), in.readInt(), in.readUTF(), in.readInt(), in.readInt(), in.readInt());
                default -> throw new IllegalArgumentException("not a staff order");
            });
        });
    }


    /** An account made, for every world's account index: its rank the group, the account's in every realm. */
    public record Account(String realm, String username, String formerName, int groupId) {}

    public static byte[] presence(Presence p) {
        return write(out -> {
            out.writeLong(p.hash);
            out.writeLong(p.epoch);
            out.writeInt(p.world);
            out.writeLong(p.instance);
            out.writeUTF(p.worldName);
            out.writeUTF(p.username);
            out.writeUTF(p.formerName);
            out.writeByte(p.blockPrivate);
            out.writeBoolean(p.mod);
            out.writeBoolean(p.elevated);
            out.writeInt(p.icon);
            out.writeInt(p.index);
            longs(out, p.friends);
            longs(out, p.ignores);
            out.writeBoolean(p.clans);
            out.writeShort(p.realm);
        });
    }

    public static Presence presence(byte[] b) {
        return read(b, in -> new Presence(in.readLong(), in.readLong(), in.readInt(), in.readLong(), in.readUTF(), in.readUTF(),
                in.readUTF(), in.readByte(), in.readBoolean(), in.readBoolean(), in.readInt(), in.readInt(), longs(in), longs(in),
                in.readBoolean(), in.readShort()));
    }

    public static byte[] account(Account a) {
        return write(out -> {
            out.writeUTF(a.realm);
            out.writeUTF(a.username);
            out.writeUTF(a.formerName);
            out.writeInt(a.groupId);
        });
    }

    public static Account account(byte[] b) {
        return read(b, in -> new Account(in.readUTF(), in.readUTF(), in.readUTF(), in.readInt()));
    }

    /** {@code s} on the bus, to every world, the sender's among them: its JVM's links are ended too. */
    public static Message mapSession(fastrsc.server.social.MapSession s) {
        return Message.of(Message.ALL_WORLDS, MAP_SESSION, write(out -> {
            out.writeUTF(s.key());
            out.writeBoolean(s.ended());
            out.writeLong(s.atMs());
        }));
    }

    /** The name of a character world {@code world} holds for a map login, to that world alone. */
    public static Message mapYield(int world, String name) {
        return Message.of(world, MAP_YIELD, write(out -> out.writeUTF(name)));
    }

    public static String mapYield(byte[] b) {
        return read(b, in -> in.readUTF());
    }

    /** A change the sender's session numbered {@code session} made to the name's socials, for every world, the sender too. */
    public static Message socials(long hash, long session, Notice.SocialChange change) {
        byte[] n = notice(hash, new Notice.Socials(hash, change));
        return Message.of(Message.ALL_WORLDS, SOCIALS, write(out -> {
            out.writeLong(hash);
            out.writeLong(session);
            out.write(n);
        }));
    }

    /** A change to a name's socials: the name's hash, the number of the sender's session that made it, the change. */
    public record Social(long hash, long session, Notice.SocialChange change) {}

    public static Social socials(byte[] b) {
        long[] head = read(b, in -> new long[] {in.readLong(), in.readLong()});
        if (!(notice(Arrays.copyOfRange(b, 16, b.length)) instanceof Notice.Socials s)) {
            throw new IllegalArgumentException("not a social change");
        }
        return new Social(head[0], head[1], s.change());
    }

    public static fastrsc.server.social.MapSession mapSession(byte[] b) {
        return read(b, in -> new fastrsc.server.social.MapSession(in.readUTF(), in.readBoolean(), in.readLong()));
    }

    /** A notice, for {@code to} (0 for every player). */
    public static byte[] notice(long to, Notice n) {
        return write(out -> {
            out.writeLong(to);
            switch (n) {
                case Notice.LoggedIn li -> {
                    out.writeByte(0);
                    out.writeLong(li.usernameHash());
                }
                case Notice.LoggedOut lo -> {
                    out.writeByte(1);
                    out.writeLong(lo.usernameHash());
                    string(out, lo.username());
                    string(out, lo.formerName());
                }
                case Notice.PrivateBlockChanged pc -> {
                    out.writeByte(2);
                    out.writeLong(pc.usernameHash());
                    string(out, pc.username());
                    string(out, pc.formerName());
                    out.writeInt(pc.index());
                }
                case Notice.FriendUpdate fu -> {
                    out.writeByte(3);
                    out.writeLong(fu.about());
                    string(out, fu.name());
                    string(out, fu.formerName());
                }
                case Notice.PrivateMessage pm -> {
                    out.writeByte(4);
                    out.writeLong(pm.from());
                    string(out, pm.fromName());
                    out.writeInt(pm.fromIcon());
                    string(out, pm.message());
                    out.writeInt(pm.fromIconAuthentic());
                    out.writeInt(pm.fromWorld());
                }
                case Notice.GlobalMessage gm -> {
                    out.writeByte(5);
                    out.writeByte(gm.channel().ordinal());
                    out.writeLong(gm.from());
                    out.writeUTF(gm.fromName());
                    out.writeInt(gm.fromGroup());
                    out.writeUTF(gm.message());
                    // After every field an older jar reads.
                    out.writeInt(gm.fromPreferredIcon());
                }
                case Notice.Socials t -> {
                    out.writeByte(6);
                    out.writeLong(t.usernameHash());
                    switch (t.change()) {
                        case Notice.SocialChange.FriendAdded f -> {
                            out.writeByte(0);
                            out.writeLong(f.hash());
                            string(out, f.name());
                            string(out, f.formerName());
                        }
                        case Notice.SocialChange.FriendRemoved f -> {
                            out.writeByte(1);
                            out.writeLong(f.hash());
                        }
                        case Notice.SocialChange.IgnoreAdded g -> {
                            out.writeByte(2);
                            out.writeLong(g.hash());
                            out.writeLong(g.formerHash());
                        }
                        case Notice.SocialChange.DelayedIgnoreAdded g -> {
                            out.writeByte(3);
                            out.writeLong(g.hash());
                            out.writeLong(g.expires());
                        }
                        case Notice.SocialChange.IgnoreRemoved g -> {
                            out.writeByte(4);
                            out.writeLong(g.hash());
                        }
                        case Notice.SocialChange.PrivacyChanged c -> {
                            out.writeByte(5);
                            out.writeByte(c.setting());
                            out.writeByte(c.value());
                        }
                    }
                }
            }
        });
    }

    /** The notice's recipient: 0 for every player. */
    public static long noticeTo(byte[] b) {
        return read(b, DataInputStream::readLong);
    }

    public static Notice notice(byte[] b) {
        return read(b, in -> {
            in.readLong();
            return switch (in.readByte()) {
                case 0 -> new Notice.LoggedIn(in.readLong());
                case 1 -> new Notice.LoggedOut(in.readLong(), string(in), string(in));
                case 2 -> new Notice.PrivateBlockChanged(in.readLong(), string(in), string(in), in.readInt());
                case 3 -> new Notice.FriendUpdate(in.readLong(), string(in), string(in));
                case 4 -> new Notice.PrivateMessage(in.readLong(), string(in), in.readInt(), string(in), in.readInt(), in.readInt());
                case 5 -> {
                    Notice.Channel channel = Notice.Channel.values()[in.readByte()];
                    long from = in.readLong();
                    String fromName = in.readUTF();
                    int fromGroup = in.readInt();
                    String message = in.readUTF();
                    // An older jar's line has no chosen icon.
                    yield new Notice.GlobalMessage(channel, from, fromName, fromGroup, in.available() > 0 ? in.readInt() : -1, message,
                            false);
                }
                case 6 -> {
                    long hash = in.readLong();
                    Notice.SocialChange change = switch (in.readByte()) {
                        case 0 -> new Notice.SocialChange.FriendAdded(in.readLong(), string(in), string(in));
                        case 1 -> new Notice.SocialChange.FriendRemoved(in.readLong());
                        case 2 -> new Notice.SocialChange.IgnoreAdded(in.readLong(), in.readLong());
                        case 3 -> new Notice.SocialChange.DelayedIgnoreAdded(in.readLong(), in.readLong());
                        case 4 -> new Notice.SocialChange.IgnoreRemoved(in.readLong());
                        case 5 -> new Notice.SocialChange.PrivacyChanged(in.readByte(), in.readByte());
                        default -> throw new IllegalArgumentException("not a social change");
                    };
                    yield new Notice.Socials(hash, change);
                }
                default -> throw new IllegalArgumentException("not a notice");
            };
        });
    }

    /** The player a notice is about: who logged in or out, changed a setting, or sent the message. */
    public static long subject(Notice n) {
        return switch (n) {
            case Notice.LoggedIn li -> li.usernameHash();
            case Notice.LoggedOut lo -> lo.usernameHash();
            case Notice.PrivateBlockChanged pc -> pc.usernameHash();
            case Notice.FriendUpdate fu -> fu.about();
            case Notice.PrivateMessage pm -> pm.from();
            case Notice.GlobalMessage gm -> gm.from();
            case Notice.Socials t -> t.usernameHash();
        };
    }

    private static void string(DataOutputStream out, String s) throws IOException {
        out.writeBoolean(s != null);
        if (s != null) {
            out.writeUTF(s);
        }
    }

    private static String string(DataInputStream in) throws IOException {
        return in.readBoolean() ? in.readUTF() : null;
    }

    /** The user's flags: a byte of which are set (1 the mute's end, 2 the global mute's, 4 the shadow mute), then each. */
    private static void flags(DataOutputStream out, fastrsc.server.persist.CharacterStore.UserFlags f) throws IOException {
        out.writeByte((f.muteExpires() != null ? 1 : 0) | (f.globalMute() != null ? 2 : 0) | (f.shadowMute() != null ? 4 : 0));
        if (f.muteExpires() != null) {
            out.writeLong(f.muteExpires());
        }
        if (f.globalMute() != null) {
            out.writeLong(f.globalMute());
        }
        if (f.shadowMute() != null) {
            out.writeBoolean(f.shadowMute());
        }
        out.writeBoolean(f.mapHidden());
    }

    private static fastrsc.server.persist.CharacterStore.UserFlags flags(DataInputStream in) throws IOException {
        int set = in.readByte();
        Long muteExpires = (set & 1) != 0 ? in.readLong() : null;
        Long globalMute = (set & 2) != 0 ? in.readLong() : null;
        Boolean shadowMute = (set & 4) != 0 ? in.readBoolean() : null;
        return new fastrsc.server.persist.CharacterStore.UserFlags(muteExpires, globalMute, shadowMute, in.readBoolean());
    }

    private static void longs(DataOutputStream out, long[] v) throws IOException {
        out.writeInt(v.length);
        for (long l : v) {
            out.writeLong(l);
        }
    }

    private static long[] longs(DataInputStream in) throws IOException {
        long[] v = new long[in.readInt()];
        for (int i = 0; i < v.length; i++) {
            v[i] = in.readLong();
        }
        return v;
    }

    public static byte[] auction(fastrsc.server.market.AuctionNews n) {
        return write(out -> {
            out.writeUTF(n.realm());
            switch (n) {
                case fastrsc.server.market.AuctionNews.Rows r -> {
                    out.writeByte(1);
                    out.writeInt(r.auctions().size());
                    for (fastrsc.server.market.AuctionStore.Auction a : r.auctions()) {
                        out.writeInt(a.id());
                        out.writeInt(a.itemId());
                        out.writeInt(a.amount());
                        out.writeInt(a.amountLeft());
                        out.writeInt(a.price());
                        out.writeInt(a.seller());
                        text(out, a.sellerName());
                        text(out, a.buyers());
                        out.writeBoolean(a.soldOut());
                        out.writeBoolean(a.cancelled());
                        out.writeLong(a.time());
                        out.writeInt(a.version());
                    }
                    out.writeInt(r.claims().size());
                    for (fastrsc.server.market.AuctionStore.Claim c : r.claims()) {
                        out.writeInt(c.id());
                        out.writeInt(c.playerId());
                        out.writeInt(c.itemId());
                        out.writeInt(c.amount());
                        out.writeLong(c.time());
                        out.writeLong(c.claimTime());
                        out.writeBoolean(c.claimed());
                        text(out, c.explanation());
                        out.writeInt(c.version());
                    }
                }
                case fastrsc.server.market.AuctionNews.Sold s -> {
                    out.writeByte(2);
                    out.writeInt(s.seller());
                    lines(out, s.lines());
                }
            }
        });
    }

    public static fastrsc.server.market.AuctionNews auction(byte[] b) {
        return read(b, in -> {
            String realm = in.readUTF();
            return switch (in.readByte()) {
                case 1 -> {
                    List<fastrsc.server.market.AuctionStore.Auction> auctions = new java.util.ArrayList<>();
                    for (int n = in.readInt(); n > 0; n--) {
                        auctions.add(new fastrsc.server.market.AuctionStore.Auction(in.readInt(), in.readInt(), in.readInt(), in.readInt(),
                                in.readInt(), in.readInt(), text(in), text(in), in.readBoolean(), in.readBoolean(), in.readLong(), in.readInt()));
                    }
                    List<fastrsc.server.market.AuctionStore.Claim> claims = new java.util.ArrayList<>();
                    for (int n = in.readInt(); n > 0; n--) {
                        claims.add(new fastrsc.server.market.AuctionStore.Claim(in.readInt(), in.readInt(), in.readInt(), in.readInt(),
                                in.readLong(), in.readLong(), in.readBoolean(), text(in), in.readInt()));
                    }
                    yield new fastrsc.server.market.AuctionNews.Rows(realm, auctions, claims);
                }
                case 2 -> new fastrsc.server.market.AuctionNews.Sold(realm, in.readInt(), lines(in));
                default -> throw new IllegalArgumentException("not an auction message");
            };
        });
    }

    /** A string of any length, as UTF-8 bytes after their count: a listing's buyers grow past {@code writeUTF}'s 65,535. */
    private static void text(DataOutputStream out, String s) throws IOException {
        byte[] b = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        out.writeInt(b.length);
        out.write(b);
    }

    private static String text(DataInputStream in) throws IOException {
        byte[] b = new byte[in.readInt()];
        in.readFully(b);
        return new String(b, java.nio.charset.StandardCharsets.UTF_8);
    }

    private interface Writer {
        void write(DataOutputStream out) throws IOException;
    }

    private interface Reader<T> {
        T read(DataInputStream in) throws IOException;
    }

    private static byte[] write(Writer w) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream(64);
        try (DataOutputStream out = new DataOutputStream(bytes)) {
            w.write(out);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return bytes.toByteArray();
    }

    private static void lines(DataOutputStream out, List<String> lines) throws IOException {
        out.writeShort(lines.size());
        for (String l : lines) {
            out.writeUTF(l);
        }
    }

    private static List<String> lines(DataInputStream in) throws IOException {
        List<String> out = new java.util.ArrayList<>();
        for (int n = in.readShort(); n > 0; n--) {
            out.add(in.readUTF());
        }
        return out;
    }

    private static <T> T read(byte[] b, Reader<T> r) {
        try (DataInputStream in = new DataInputStream(new ByteArrayInputStream(b))) {
            return r.read(in);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
