import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HexFormat;
import java.util.List;
import java.util.stream.Stream;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamConstants;
import javax.xml.stream.XMLStreamReader;

/**
 * Writes xml_tree.txt, the vectors of game-data's XmlTreeParityTest: every XML of the conf tree's {@code defs} as the
 * JDK's StAX reader reads it ({@code XmlTreeParityTest.java:64}, {@code stax}), each tree by its count of elements and
 * the SHA-256 of {@link #canonical}; then {@code ObjectTelePoints.xml}'s points as the StAX loop of {@code
 * XmlTreeParityTest.java:94} ({@code staxTelePoints}) reads them. {@code java rust/game-data/tests/java/XmlTreeVectors.java
 * hbj/openrsc/server/conf/server/defs rust/game-data/tests/vectors}, with the JDK the server runs, whenever the conf
 * tree's XMLs change.
 */
public final class XmlTreeVectors {

    record Ref(String name, String text, List<Ref> children) {}

    public static void main(String[] args) throws Exception {
        Path defs = Path.of(args[0]);
        StringBuilder out = new StringBuilder();
        List<Path> files;
        try (Stream<Path> walk = Files.walk(defs)) {
            files = walk.filter(p -> p.toString().endsWith(".xml")).sorted().toList();
        }
        for (Path f : files) {
            Ref tree = stax(f);
            StringBuilder c = new StringBuilder();
            canonical(tree, c);
            String sha = HexFormat.of().formatHex(
                    MessageDigest.getInstance("SHA-256").digest(c.toString().getBytes(StandardCharsets.UTF_8)));
            out.append("tree ").append(defs.relativize(f)).append(' ').append(count(tree)).append(' ').append(sha)
                    .append('\n');
        }
        for (String p : staxTelePoints(defs.resolve("extras/ObjectTelePoints.xml"))) {
            out.append("point ").append(p).append('\n');
        }
        Path dir = Path.of(args[1]);
        Files.createDirectories(dir);
        Files.writeString(dir.resolve("xml_tree.txt"), out.toString(), StandardCharsets.UTF_8);
    }

    /** A tree as text no two trees share: each name and text by its length in UTF-8 bytes, then its children. */
    static void canonical(Ref r, StringBuilder out) {
        out.append(r.name().getBytes(StandardCharsets.UTF_8).length).append(':').append(r.name());
        out.append(r.text().getBytes(StandardCharsets.UTF_8).length).append(':').append(r.text());
        out.append(r.children().size()).append('(');
        for (Ref c : r.children()) {
            canonical(c, out);
        }
        out.append(')');
    }

    static int count(Ref r) {
        int n = 1;
        for (Ref c : r.children()) {
            n += count(c);
        }
        return n;
    }

    /** XmlTreeParityTest.java:64-92. */
    static Ref stax(Path file) throws Exception {
        try (InputStream in = Files.newInputStream(file)) {
            XMLStreamReader r = XMLInputFactory.newDefaultFactory().createXMLStreamReader(in);
            Deque<String> names = new ArrayDeque<>();
            Deque<StringBuilder> texts = new ArrayDeque<>();
            Deque<List<Ref>> kids = new ArrayDeque<>();
            kids.push(new ArrayList<>());
            while (r.hasNext()) {
                switch (r.next()) {
                    case XMLStreamConstants.START_ELEMENT -> {
                        names.push(r.getLocalName());
                        texts.push(new StringBuilder());
                        kids.push(new ArrayList<>());
                    }
                    case XMLStreamConstants.CHARACTERS, XMLStreamConstants.CDATA -> {
                        if (!texts.isEmpty()) {
                            texts.peek().append(r.getText());
                        }
                    }
                    case XMLStreamConstants.END_ELEMENT -> {
                        Ref node = new Ref(names.pop(), texts.pop().toString().trim(), kids.pop());
                        kids.peek().add(node);
                    }
                    default -> {}
                }
            }
            return kids.pop().get(0);
        }
    }

    /** XmlTreeParityTest.java:94-149, each point as {@code x y dest_x dest_y command}. */
    static List<String> staxTelePoints(Path file) throws Exception {
        List<String> out = new ArrayList<>();
        try (InputStream in = Files.newInputStream(file)) {
            XMLStreamReader r = XMLInputFactory.newDefaultFactory().createXMLStreamReader(in);
            int entryX = 0;
            int entryY = 0;
            int destX = 0;
            int destY = 0;
            String command = null;
            int section = 0;
            String element = "";
            while (r.hasNext()) {
                int ev = r.next();
                if (ev == XMLStreamConstants.START_ELEMENT) {
                    String n = r.getLocalName();
                    if (n.equals("Point")) {
                        section = 1;
                    } else if (n.equals("TelePoint")) {
                        section = 2;
                    } else {
                        element = n;
                    }
                } else if (ev == XMLStreamConstants.CHARACTERS) {
                    String t = r.getText().trim();
                    if (t.isEmpty()) {
                        continue;
                    }
                    if (element.equals("x") && section == 1) {
                        entryX = Integer.parseInt(t);
                    } else if (element.equals("y") && section == 1) {
                        entryY = Integer.parseInt(t);
                    } else if (element.equals("x") && section == 2) {
                        destX = Integer.parseInt(t);
                    } else if (element.equals("y") && section == 2) {
                        destY = Integer.parseInt(t);
                    } else if (element.equals("command")) {
                        command = t;
                    }
                } else if (ev == XMLStreamConstants.END_ELEMENT) {
                    String n = r.getLocalName();
                    if (n.equals("entry") && command != null) {
                        out.add(entryX + " " + entryY + " " + destX + " " + destY + " " + command);
                        command = null;
                    }
                    if (n.equals("Point") || n.equals("TelePoint")) {
                        section = 0;
                    }
                    element = "";
                }
            }
        }
        return out;
    }
}
