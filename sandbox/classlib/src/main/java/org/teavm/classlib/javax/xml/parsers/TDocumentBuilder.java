package org.teavm.classlib.javax.xml.parsers;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.teavm.classlib.org.w3c.dom.TDocument;
import org.teavm.classlib.org.w3c.dom.TElement;
import org.teavm.classlib.org.w3c.dom.TNode;
import org.teavm.classlib.org.xml.sax.TSAXException;

/**
 * {@code javax.xml.parsers.DocumentBuilder}, non-validating: elements and their text, with comments, processing
 * instructions and the document type skipped, CDATA sections and the predefined and character entities read as text, and
 * line ends normalised as XML 1.0 §2.11 says. Attributes are not kept.
 */
public class TDocumentBuilder {
    public TDocument parse(InputStream in) throws IOException, TSAXException {
        String s = new String(in.readAllBytes(), StandardCharsets.UTF_8).replace("\r\n", "\n").replace('\r', '\n');
        Parser p = new Parser(s);
        El root = p.document();
        return () -> root;
    }

    abstract static class N implements TNode {
        N next;

        @Override
        public TNode getNextSibling() {
            return next;
        }

        @Override
        public TNode getFirstChild() {
            return null;
        }
    }

    static final class Text extends N {
        final String text;

        Text(String text) {
            this.text = text;
        }

        @Override
        public String getTextContent() {
            return text;
        }
    }

    static final class El extends N implements TElement {
        final String tag;
        final List<N> children = new ArrayList<>();

        El(String tag) {
            this.tag = tag;
        }

        @Override
        public String getTagName() {
            return tag;
        }

        @Override
        public TNode getFirstChild() {
            return children.isEmpty() ? null : children.get(0);
        }

        @Override
        public String getTextContent() {
            if (children.size() == 1 && children.get(0) instanceof Text t) {
                return t.text;
            }
            StringBuilder b = new StringBuilder();
            for (N c : children) {
                b.append(c.getTextContent());
            }
            return b.toString();
        }

        void add(N c) {
            if (!children.isEmpty()) {
                children.get(children.size() - 1).next = c;
            }
            children.add(c);
        }
    }

    static final class Parser {
        private final String s;
        private int i;

        Parser(String s) {
            this.s = s;
        }

        El document() throws TSAXException {
            El root = null;
            while (i < s.length()) {
                if (s.startsWith("<?", i)) {
                    skipPast("?>");
                } else if (s.startsWith("<!--", i)) {
                    skipPast("-->");
                } else if (s.startsWith("<!", i)) {
                    skipPast(">");
                } else if (s.charAt(i) == '<') {
                    if (root != null) {
                        throw new TSAXException("two root elements");
                    }
                    root = element();
                } else {
                    i++;
                }
            }
            if (root == null) {
                throw new TSAXException("no root element");
            }
            return root;
        }

        private void skipPast(String end) throws TSAXException {
            int j = s.indexOf(end, i);
            if (j < 0) {
                throw new TSAXException("unterminated " + end);
            }
            i = j + end.length();
        }

        private El element() throws TSAXException {
            i++;
            int start = i;
            while (i < s.length() && !Character.isWhitespace(s.charAt(i)) && s.charAt(i) != '>' && s.charAt(i) != '/') {
                i++;
            }
            El e = new El(s.substring(start, i));
            while (i < s.length() && s.charAt(i) != '>') {
                char c = s.charAt(i);
                if (c == '"' || c == '\'') {
                    int j = s.indexOf(c, i + 1);
                    i = j + 1;
                } else if (c == '/' && i + 1 < s.length() && s.charAt(i + 1) == '>') {
                    i += 2;
                    return e;
                } else {
                    i++;
                }
            }
            i++;
            StringBuilder text = new StringBuilder();
            while (i < s.length()) {
                if (s.startsWith("</", i)) {
                    flush(e, text);
                    skipPast(">");
                    return e;
                } else if (s.startsWith("<!--", i)) {
                    skipPast("-->");
                } else if (s.startsWith("<![CDATA[", i)) {
                    int j = s.indexOf("]]>", i);
                    text.append(s, i + 9, j);
                    i = j + 3;
                } else if (s.startsWith("<?", i)) {
                    skipPast("?>");
                } else if (s.charAt(i) == '<') {
                    flush(e, text);
                    e.add(element());
                } else if (s.charAt(i) == '&') {
                    int j = s.indexOf(';', i);
                    text.append(entity(s.substring(i + 1, j)));
                    i = j + 1;
                } else {
                    text.append(s.charAt(i++));
                }
            }
            throw new TSAXException("unterminated <" + e.tag + ">");
        }

        private static void flush(El e, StringBuilder text) {
            if (text.length() > 0) {
                e.add(new Text(text.toString()));
                text.setLength(0);
            }
        }

        private static String entity(String name) throws TSAXException {
            switch (name) {
                case "lt": return "<";
                case "gt": return ">";
                case "amp": return "&";
                case "quot": return "\"";
                case "apos": return "'";
                default:
                    if (name.startsWith("#x")) {
                        return new String(Character.toChars(Integer.parseInt(name.substring(2), 16)));
                    }
                    if (name.startsWith("#")) {
                        return new String(Character.toChars(Integer.parseInt(name.substring(1))));
                    }
                    throw new TSAXException("unknown entity &" + name + ";");
            }
        }
    }
}
