package fastrsc.backbone.importer;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;

/**
 * What an import does where the hosting policy chooses (design §9): each hook answers for one account.
 *
 * <p>The user's decisions are fixed rules of the {@link Importer}, not hooks: one import per (source server, upstream
 * account), ever; the source's bans, mutes and offences ignored; the name the one the importer is handed, free across
 * the deployment and outside upstream's reserved names; clans left behind. What stays a hook is where each source's
 * characters go ({@link #realmFor}, configuration: {@code import.<source> = <realm>} in the deployment config), the
 * group a source group becomes ({@link #group}: by default a player, the user's decision that upstream staff are not
 * fastrsc staff), and the auction house ({@link #market}: by default carried into the realm's, the user's decision).
 *
 * <p>Every hook sees the {@link Candidate}: the source server, the upstream account and its username, and when the
 * export was taken.
 */
public interface ImportPolicy {

    /** The account being imported. */
    record Candidate(String sourceServer, long sourceAccount, String username, long exportedAt) {}

    /**
     * Upstream's {@code players.banned} and {@code muted} ("0" none, "-1" for good, else epoch milliseconds until) and
     * {@code offences}, recorded with the import and otherwise ignored.
     */
    record Sanctions(String banned, String muted, int offences) {}

    /** The realm a source server's characters go to; empty refuses the account. */
    Optional<String> realmFor(Candidate c);

    /** The account has auctions or auction claims on its server. */
    MarketDecision market(Candidate c, int auctions, int claims);

    /** The account is in a group other than upstream's {@code USER} (10, Group.java:16): staff, a tester, a player mod. */
    GroupDecision group(Candidate c, int sourceGroup);

    sealed interface MarketDecision {
        record Refuse(String why) implements MarketDecision {}

        /** Imported without them. */
        record Drop() implements MarketDecision {}

        /**
         * Into the realm's auction house under new ids: each listing still on sale a listing of the imported character's,
         * each claim not collected a claim of its; the rest kept aside. While a running world owns the house, which numbers
         * its rows from what it loaded, the bank's answer instead.
         */
        record Carry() implements MarketDecision {}

        /**
         * Each listing still on sale's unsold items, and each claim not collected (a sale's coins, an expired or
         * cancelled listing's items), into the imported character's bank, as a cancel and a collection put them there
         * (CancelMarketItemTask.java:52-56, PlayerCollectItemsTask.java:40-48).
         */
        record Bank() implements MarketDecision {}
    }

    sealed interface GroupDecision {
        record Refuse(String why) implements GroupDecision {}

        /** Imported as an ordinary player, group 10. */
        record Demote() implements GroupDecision {}

        /** Imported in its source group. */
        record Keep() implements GroupDecision {}

        /** Imported in {@code group}. */
        record Assign(int group) implements GroupDecision {}
    }

    /** The groups upstream knows (Group.java:8-30), by id. */
    Map<Integer, String> GROUPS = Map.of(0, "Owner", 1, "Admin", 2, "Super Moderator", 3, "Moderator", 5, "Developer", 7, "Event",
            8, "Player Moderator", 9, "Tester", 10, "User");

    /** No source mapped to a realm; every source group a player, the auction house carried. */
    ImportPolicy UNMAPPED = builder().build();

    /** {@link #UNMAPPED} with its answers replaced one at a time, so a decision is a line where the policy is built. */
    static Builder builder() {
        return new Builder();
    }

    final class Builder {
        private Map<String, String> realms = Map.of();
        private MarketDecision market = new MarketDecision.Carry();
        private GroupDecision group = new GroupDecision.Demote();
        private final Map<Integer, GroupDecision> byGroup = new HashMap<>();

        /**
         * Source server name to realm, as the deployment config's {@code import.<source>} keys give it; a source is
         * matched ignoring case, as metadata.txt's Server or an operator names it.
         */
        public Builder realms(Map<String, String> sourceToRealm) {
            Map<String, String> lower = new HashMap<>();
            sourceToRealm.forEach((k, v) -> lower.put(k.toLowerCase(Locale.ROOT), v));
            this.realms = Map.copyOf(lower);
            return this;
        }

        /** What every source group but one {@link #group} names becomes. */
        public Builder groups(GroupDecision d) {
            this.group = d;
            return this;
        }

        /** What source group {@code sourceGroup} becomes. */
        public Builder group(int sourceGroup, GroupDecision d) {
            byGroup.put(sourceGroup, d);
            return this;
        }

        public Builder market(MarketDecision d) {
            this.market = d;
            return this;
        }

        public ImportPolicy build() {
            Map<String, String> r = realms;
            MarketDecision m = market;
            GroupDecision g = group;
            Map<Integer, GroupDecision> each = Map.copyOf(byGroup);
            return new ImportPolicy() {
                @Override
                public Optional<String> realmFor(Candidate c) {
                    return Optional.ofNullable(r.get(c.sourceServer().toLowerCase(Locale.ROOT)));
                }

                @Override
                public MarketDecision market(Candidate c, int auctions, int claims) {
                    return m;
                }

                @Override
                public GroupDecision group(Candidate c, int sourceGroup) {
                    return each.getOrDefault(sourceGroup, g);
                }
            };
        }
    }

    /**
     * The policy a deployment config names: the realm map ({@code import.<source> = <realm>}), and the operator's
     * answers to the open hooks.
     *
     * <pre>
     * import_group.&lt;source group&gt; = &lt;group&gt; | keep | refuse    (default: every source group to 10, a player)
     * import_market = carry | bank | drop | refuse                      (default: carry)
     * </pre>
     */
    static ImportPolicy configured(Map<String, String> sourceToRealm, java.util.Properties p) {
        Builder b = builder().realms(sourceToRealm);
        for (String key : p.stringPropertyNames()) {
            if (!key.startsWith("import_group.")) {
                continue;
            }
            int source = Integer.parseInt(key.substring("import_group.".length()).trim());
            String v = p.getProperty(key).trim().toLowerCase(Locale.ROOT);
            b.group(source, switch (v) {
                case "keep" -> new GroupDecision.Keep();
                case "refuse" -> new GroupDecision.Refuse("source group " + source + ": refused by import_group." + source);
                default -> {
                    int to = Integer.parseInt(v);
                    if (!GROUPS.containsKey(to)) {
                        throw new IllegalArgumentException(key + " names group " + to + ", which upstream has not (Group.java:8-30)");
                    }
                    yield to == 10 ? new GroupDecision.Demote() : new GroupDecision.Assign(to);
                }
            });
        }
        String market = p.getProperty("import_market", "carry").trim().toLowerCase(Locale.ROOT);
        b.market(switch (market) {
            case "bank" -> new MarketDecision.Bank();
            case "drop" -> new MarketDecision.Drop();
            case "carry" -> new MarketDecision.Carry();
            case "refuse" -> new MarketDecision.Refuse("refused by import_market");
            default -> throw new IllegalArgumentException("import_market is bank, drop, carry or refuse, not " + market);
        });
        return b.build();
    }
}
