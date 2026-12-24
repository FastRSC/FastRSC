package fastrsc.tools.content;

import java.util.Set;

/** Java names as the Rust translation writes them. */
final class RustNames {

    private RustNames() {}

    private static final Set<String> KEYWORDS = Set.of("as", "break", "const", "continue", "crate", "else", "enum", "extern",
            "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
            "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async",
            "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized",
            "virtual", "yield", "try", "gen", "cx", "this");

    /** {@code getNPCsInArea} as {@code get_npcs_in_area}; a Rust keyword, and the context's name, gain an underscore. */
    static String snake(String java) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < java.length(); i++) {
            char c = java.charAt(i);
            if (Character.isUpperCase(c)) {
                boolean prevLower = i > 0 && (Character.isLowerCase(java.charAt(i - 1)) || Character.isDigit(java.charAt(i - 1)));
                boolean nextLower = i + 1 < java.length() && Character.isLowerCase(java.charAt(i + 1));
                boolean prevUpper = i > 0 && Character.isUpperCase(java.charAt(i - 1));
                // "NPCs" is one word: the lower-case letter that ends an acronym's plural starts none.
                boolean plural = nextLower && java.charAt(i + 1) == 's' && (i + 2 == java.length() || Character.isUpperCase(java.charAt(i + 2)));
                if (b.length() > 0 && b.charAt(b.length() - 1) != '_' && (prevLower || (prevUpper && nextLower && !plural))) {
                    b.append('_');
                }
                b.append(Character.toLowerCase(c));
            } else if (c == '$') {
                b.append('_');
            } else {
                b.append(c);
            }
        }
        String s = b.toString();
        if (s.isEmpty() || s.equals("_")) {
            return "_";
        }
        return KEYWORDS.contains(s) ? s + "_" : s;
    }

    /** A constant's name: Java's, upper-cased where it was written in camel case. */
    static String constant(String name) {
        return snake(name).toUpperCase(java.util.Locale.ROOT);
    }

    /** A string as a Rust literal. */
    static String literal(String value) {
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"' -> b.append("\\\"");
                case '\\' -> b.append("\\\\");
                case '\n' -> b.append("\\n");
                case '\r' -> b.append("\\r");
                case '\t' -> b.append("\\t");
                case '{', '}' -> b.append(c);
                default -> {
                    if (c < 0x20 || c == 0x7f) {
                        b.append(String.format("\\u{%x}", (int) c));
                    } else {
                        b.append(c);
                    }
                }
            }
        }
        return b.append('"').toString();
    }

    /** A string's text inside a {@code format!} literal: braces doubled. */
    static String formatText(String value) {
        String lit = literal(value);
        return lit.substring(1, lit.length() - 1).replace("{", "{{").replace("}", "}}");
    }
}
