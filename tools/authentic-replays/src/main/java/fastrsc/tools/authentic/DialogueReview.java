package fastrsc.tools.authentic;

import java.io.PrintStream;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.stream.Collectors;

/**
 * The texts {@link Dialogue} could not match verbatim, with what upstream's call sites
 * ({@link Sources}) say about each, for review by hand: the shapes that match it, the closest
 * entries, the channel each sends on, and where the recordings show it. Also every server message
 * whose upstream call site fixes a type Jagex did not send, and every text upstream sends on
 * another channel (a message where Jagex had an NPC say it, say).
 *
 * <p>{@code dialogue-review.tsv}: the near, template-near and missing texts, and the template
 * texts no single call site produces. {@code dialogue-types.tsv}: the type and channel
 * differences, after a summary of agreements.
 */
final class DialogueReview {

    private static final Set<Sources.Channel> MESSAGE_CHANNELS =
        EnumSet.of(Sources.Channel.GAME, Sources.Channel.QUEST, Sources.Channel.TRADE, Sources.Channel.INVENTORY);

    private final Collection<Dialogue.Text> texts;
    private final Sources sources;

    DialogueReview(Collection<Dialogue.Text> texts, Sources sources) {
        this.texts = texts;
        this.sources = sources;
    }

    void write(PrintStream review, PrintStream types) {
        review.println("kind\tmatch\tcount\trecordings\ttypes\tspeakers\ttext\tclassifier\tsources exact\tshapes\tshapes loose\tnearest 1"
            + "\tnearest 2\tnearest 3\tcontexts\texamples");
        for (Dialogue.Text t : texts) {
            if (t.match == Dialogue.Match.BLANK) {
                continue;
            }
            List<Sources.Lit> exact = sources.exact(t.text);
            List<Sources.Lit> variants = t.match == Dialogue.Match.EXACT ? variants(t.text) : List.of();
            if (t.match == Dialogue.Match.EXACT && exact.stream().anyMatch(l -> authentic(l.site().file())) && variants.isEmpty()) {
                continue;
            }
            List<Sources.Shape> shapes = covering(sources.shapesMatching(t.text), t.text);
            if (t.match == Dialogue.Match.TEMPLATE && (!exact.isEmpty() || !shapes.isEmpty())) {
                continue;
            }
            List<Sources.Shape> loose = t.match == Dialogue.Match.TEMPLATE ? List.of() : covering(sources.shapesMatchingLoose(t.text), t.text);
            List<Sources.Near> near = sources.nearest(t.text, 3);
            String match = t.match != Dialogue.Match.EXACT ? t.match.name()
                : exact.stream().anyMatch(l -> authentic(l.site().file())) ? "EXACT_WITH_VARIANT" : "EXACT_UNAUTHENTIC";
            List<String> cols = new ArrayList<>(List.of(t.kind.name(), match, Integer.toString(t.count),
                Integer.toString(t.proof.recordings.size()), t.types.toString(), String.join(", ", t.speakers.keySet()), clean(t.text),
                t.where == null ? "" : clean(t.where), lits(exact), shapes(shapes), variants.isEmpty() ? shapes(loose) : "variants: " + variantList(variants)));
            for (int i = 0; i < 3; i++) {
                cols.add(i < near.size() ? String.format(java.util.Locale.ROOT, "%.2f %s [%s/%s] \"%s\"", near.get(i).score(),
                    near.get(i).site().where(), near.get(i).site().call(), near.get(i).site().channel(), clean(near.get(i).value())) : "");
            }
            cols.add(contexts(t));
            cols.add(t.proof.cites());
            review.println(String.join("\t", cols));
        }

        Map<String, Integer> agreement = new TreeMap<>();
        List<String> rows = new ArrayList<>();
        for (Dialogue.Text t : texts) {
            if (t.match == Dialogue.Match.BLANK) {
                continue;
            }
            List<Sources.Lit> exact = sources.exact(t.text);
            List<Sources.Shape> shapes = covering(sources.shapesMatching(t.text), t.text);
            Set<Sources.Channel> channels = EnumSet.noneOf(Sources.Channel.class);
            List<String> where = new ArrayList<>();
            Set<String> calls = new TreeSet<>();
            int unrouted = 0;
            for (Sources.Lit l : exact) {
                if (l.site().channel() == null && !l.site().file().equals("names")) {
                    unrouted++;
                }
                if (l.site().channel() != null) {
                    channels.add(l.site().channel());
                    calls.add(l.site().call());
                    where.add(l.site().where() + " [" + l.site().call() + "/" + l.site().channel() + "]");
                }
            }
            if (exact.isEmpty()) {
                for (Sources.Shape s : shapes) {
                    if (s.site().channel() != null) {
                        channels.add(s.site().channel());
                        where.add(s.site().where() + " [" + s.site().call() + "/" + s.site().channel() + "] \"" + clean(s.render()) + "\"");
                    }
                }
            }
            if (channels.isEmpty()) {
                continue;
            }
            Set<Sources.Channel> sameKind = EnumSet.noneOf(Sources.Channel.class);
            for (Sources.Channel c : channels) {
                if (kindOf(c) == t.kind || spoken(kindOf(c)) && spoken(t.kind)) {
                    sameKind.add(c);
                }
            }
            String source = exact.isEmpty() ? "shape" : "literal";
            if (sameKind.isEmpty()) {
                agreement.merge(t.kind + ": sent on another channel only", 1, Integer::sum);
                rows.add(String.join("\t", "channel", t.kind.name(), t.match.name(), Integer.toString(t.count),
                    Integer.toString(t.proof.recordings.size()), t.types.toString(), String.join(", ", t.speakers.keySet()), clean(t.text),
                    channels.toString(), source, Integer.toString(unrouted), String.join(" ; ", where), contexts(t), t.proof.cites()));
                continue;
            }
            if (t.kind != Dialogue.Kind.MESSAGE || t.types.isEmpty()) {
                agreement.merge(t.kind + ": same channel", 1, Integer::sum);
                continue;
            }
            Set<Sources.Channel> typed = EnumSet.noneOf(Sources.Channel.class);
            for (Sources.Channel c : sameKind) {
                if (MESSAGE_CHANNELS.contains(c)) {
                    typed.add(c);
                }
            }
            int all = t.types.values().stream().mapToInt(Integer::intValue).sum();
            Set<String> jagex = t.types.entrySet().stream().filter(e -> e.getValue() * 20 >= all).map(e -> Sources.typeName(e.getKey()))
                .collect(Collectors.toCollection(TreeSet::new));
            Set<String> up = typed.stream().map(Enum::name).collect(Collectors.toCollection(TreeSet::new));
            if (up.isEmpty()) {
                agreement.merge("MESSAGE: upstream type not fixed at the call site", 1, Integer::sum);
                continue;
            }
            boolean overlap = jagex.stream().anyMatch(up::contains);
            String verdict = jagex.equals(up) ? "same" : !overlap ? "differs" : "overlaps";
            agreement.merge("MESSAGE type " + verdict + " (" + source + ")", 1, Integer::sum);
            if (source.equals("literal")) {
                agreement.merge("MESSAGE type " + verdict + ", Jagex " + jagex + ", upstream " + up + " by " + calls, 1, Integer::sum);
            }
            if (!verdict.equals("same")) {
                rows.add(String.join("\t", "type " + verdict, t.kind.name(), t.match.name(), Integer.toString(t.count),
                    Integer.toString(t.proof.recordings.size()), t.types.toString(), "", clean(t.text), up.toString(), source,
                    Integer.toString(unrouted), String.join(" ; ", where), contexts(t), t.proof.cites()));
            }
        }
        agreement.forEach((k, v) -> types.printf("# %s: %d%n", k, v));
        types.println("finding\tkind\tmatch\tcount\trecordings\tjagex types\tspeakers\ttext\tupstream\tsource\tunrouted literals\tupstream sites"
            + "\tcontexts\texamples");
        rows.forEach(types::println);
    }

    /**
     * Whether a literal can be what an authentic world sends: not a custom plugin, not a command, not
     * the 115 generator's word list. An exact match found only outside these (or only among item and
     * NPC names) does not show that the authentic code path sends the text.
     */
    static boolean authentic(String file) {
        return !file.contains("/custom/") && !file.contains("/commands/") && !file.contains("Payload115Generator");
    }

    /**
     * Authentic literals equal to the text once case, spacing, colour and end punctuation are
     * ignored, but not byte for byte: when one exists beside an exact literal, the code path taken
     * may be the variant's.
     */
    private List<Sources.Lit> variants(String text) {
        List<Sources.Lit> out = new ArrayList<>();
        for (Sources.Lit l : sources.byLoose.getOrDefault(Dialogue.loose(text).strip(), List.of())) {
            if (!l.value().equals(text) && authentic(l.site().file()) && l.site().channel() != null) {
                out.add(l);
            }
        }
        return out;
    }

    private static String variantList(List<Sources.Lit> lits) {
        return lits.stream().limit(4).map(l -> l.site().where() + " [" + l.site().call() + "/" + l.site().channel() + "] \"" + clean(l.value()) + "\"")
            .collect(Collectors.joining(" ; "));
    }

    /** Shapes whose literal parts make up at least half of the text: the rest are too loose to say what sent it. */
    private static List<Sources.Shape> covering(List<Sources.Shape> shapes, String text) {
        List<Sources.Shape> out = new ArrayList<>();
        for (Sources.Shape s : shapes) {
            int chars = 0;
            for (String p : s.parts()) {
                if (p != null) {
                    chars += p.length();
                }
            }
            if (chars * 2 >= text.length()) {
                out.add(s);
            }
        }
        return out;
    }

    /** Player dialogue and menu options: a chosen option is what the player says (S/plugins/Functions.java:327-365). */
    private static boolean spoken(Dialogue.Kind k) {
        return k == Dialogue.Kind.PLAYER || k == Dialogue.Kind.MENU;
    }

    private static Dialogue.Kind kindOf(Sources.Channel c) {
        return switch (c) {
            case GAME, QUEST, TRADE, INVENTORY, MESSAGE -> Dialogue.Kind.MESSAGE;
            case NPC -> Dialogue.Kind.NPC;
            case PLAYER -> Dialogue.Kind.PLAYER;
            case MENU -> Dialogue.Kind.MENU;
            case BOX -> Dialogue.Kind.BOX;
        };
    }

    private static String lits(List<Sources.Lit> lits) {
        return lits.stream().limit(4).map(l -> l.site().where() + " [" + l.site().call() + "/" + l.site().channel() + (l.joined() ? ", joined" : "")
            + "]").collect(Collectors.joining(" ; "));
    }

    private static String shapes(List<Sources.Shape> shapes) {
        return shapes.stream().limit(4).map(s -> s.site().where() + " [" + s.site().call() + "/" + s.site().channel() + "] \"" + clean(s.render())
            + "\"").collect(Collectors.joining(" ; "));
    }

    /** The four commonest contexts, with their counts. */
    static String contexts(Dialogue.Text t) {
        return t.contexts.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(4)
            .map(e -> e.getValue() + "x " + clean(e.getKey())).collect(Collectors.joining(" | "));
    }

    private static String clean(String s) {
        return s.replace('\t', ' ').replace('\n', ' ');
    }
}
