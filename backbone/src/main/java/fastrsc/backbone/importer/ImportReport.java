package fastrsc.backbone.importer;

import java.util.ArrayList;
import java.util.List;

/** What an import did with each account it was handed: imported, or refused at which hook and why. */
public record ImportReport(List<Entry> entries) {

    public enum Outcome { IMPORTED, REFUSED }

    /**
     * @param hook for a refusal, the policy hook or step that refused: realm, name, repeat, sanctions, market, group or
     *     translate
     * @param identityId the account made, 0 for none
     * @param warnings what was carried imperfectly or kept aside, for an import that went ahead
     */
    public record Entry(ImportPolicy.Candidate candidate, Outcome outcome, String hook, String why, String realm, long identityId,
            long characterId, long importId, List<String> warnings) {

        @Override
        public String toString() {
            String who = candidate.sourceServer() + "#" + candidate.sourceAccount() + " " + candidate.username();
            return outcome == Outcome.IMPORTED
                    ? who + ": imported into " + realm + " as character " + characterId + (warnings.isEmpty() ? "" : " [" + text(warnings) + "]")
                    : who + ": refused at " + hook + ": " + why;
        }

        /** The warnings as the report prints them and the {@code imports} row keeps them. */
        public static String text(List<String> warnings) {
            return String.join("; ", warnings);
        }
    }

    public List<Entry> refused() {
        return entries.stream().filter(e -> e.outcome() == Outcome.REFUSED).toList();
    }

    public List<Entry> imported() {
        return entries.stream().filter(e -> e.outcome() == Outcome.IMPORTED).toList();
    }

    static ImportReport of(List<Entry> entries) {
        return new ImportReport(List.copyOf(new ArrayList<>(entries)));
    }

    @Override
    public String toString() {
        StringBuilder b = new StringBuilder();
        for (Entry e : entries) {
            b.append(e).append('\n');
        }
        return b.toString();
    }
}
