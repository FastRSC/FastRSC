package fastrsc.launcher;

import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The lines the launcher keeps in each client's folder (docs/launcher-tunnel.md §8): the machine token as every account's
 * password, and the realm's port on this machine as the server. Each is one line of the client's own file, rewritten at
 * each launch and at a Regenerate; every other line, and every file it does not name, is the user's.
 *
 * <table>
 *   <tr><th>Client ({@code accounts})</th><th>The token</th><th>The server</th></tr>
 *   <tr><td>{@code idlersc}</td><td>{@code accounts/<name>.properties} {@code account-password=}</td>
 *       <td>{@code Cache/ip.txt}, {@code Cache/port.txt}; the account files' {@code account-server-*} lines too</td></tr>
 *   <tr><td>{@code apos}</td><td>{@code accounts/<name>.properties} {@code password=}</td>
 *       <td>{@code bot.properties} {@code host=}, {@code port=}</td></tr>
 *   <tr><td>{@code plutonium}</td><td>{@code accounts/<name>.toml} {@code pass =}</td>
 *       <td>{@code settings.toml} {@code [server] address =}; the key in the install's {@code data/RSA.json}, which it
 *       reads beside its executable</td></tr>
 *   <tr><td>{@code rsc-c}</td><td>{@code options.ini} {@code password =}</td>
 *       <td>{@code worlds.cfg}, one world: the port and the launcher's key; {@code options.ini} {@code last_world = 0}</td></tr>
 *   <tr><td>{@code java}</td><td>none: it reads {@code FASTRSC_TOKEN_FILE}</td><td>{@code Cache/ip.txt}, {@code Cache/port.txt}</td></tr>
 * </table>
 *
 * Every account file in the folder gets the token at each launch, the user's own included: our builds have no
 * password box. A folder is a realm's, and its account files are that realm's characters'. Plutonium runs each account
 * file whose {@code enabled = true}: a file made has it for the character played alone, and a Play sets it in the played
 * character's file, the line alone, leaving the others as the user has them.
 */
final class ClientConfigs {

    private ClientConfigs() {}

    static final String HOST = "127.0.0.1";

    /**
     * What a client's folder in a realm's is made for: the token, the realm's port, the user's characters in that realm,
     * the one played (or null).
     */
    record Setup(String token, int port, List<String> characters, String played, BigInteger rsaExponent, BigInteger rsaModulus) {

        /** A folder in {@code realm}'s, made for its characters in {@code d}. */
        static Setup of(Directory d, String realm, String token, int port, String played, BigInteger rsaExponent,
                BigInteger rsaModulus) {
            return new Setup(token, port, d.characterNames(realm), played, rsaExponent, rsaModulus);
        }
    }

    /** The account files and settings of {@code form} in {@code folder}, made where missing and their lines set. */
    static void write(String form, Path folder, Path install, Setup s) throws IOException {
        if (form == null) {
            return;
        }
        switch (form) {
            case "idlersc" -> {
                for (String name : s.characters()) {
                    Path f = account(folder, name, ".properties", "account-name=" + name + "\n");
                    if (f != null) {
                        Lines.set(f, null, "account-password", s.token(), Lines.Style.PROPERTIES);
                        Lines.set(f, null, "account-server-option-address", "custom", Lines.Style.PROPERTIES);
                        Lines.set(f, null, "account-server-custom-address", HOST, Lines.Style.PROPERTIES);
                        Lines.set(f, null, "account-server-option-port", "custom", Lines.Style.PROPERTIES);
                        Lines.set(f, null, "account-server-custom-port", String.valueOf(s.port()), Lines.Style.PROPERTIES);
                    }
                }
                cache(folder, s.port());
            }
            case "apos" -> {
                for (String name : s.characters()) {
                    Path f = account(folder, name, ".properties", "username=" + name + "\n");
                    if (f != null) {
                        Lines.set(f, null, "password", s.token(), Lines.Style.PROPERTIES);
                    }
                }
                Path bot = folder.resolve("bot.properties");
                Lines.set(bot, null, "host", HOST, Lines.Style.PROPERTIES);
                Lines.set(bot, null, "port", String.valueOf(s.port()), Lines.Style.PROPERTIES);
            }
            case "plutonium" -> {
                for (String name : s.characters()) {
                    // A script Plutonium ships that needs no settings: a character on Tutorial Island picks a look and
                    // skips it, any other stops at once (scripts/skip_tutorial.py).
                    Path f = account(folder, name, ".toml", "# Plutonium runs every account enabled here, each its [script]"
                            + " of scripts/.\n[account]\nuser = \"" + name + "\"\npass = \"\"\nautologin = true\nenabled = "
                            + name.equalsIgnoreCase(String.valueOf(s.played())) + "\ndebug = true\n\n"
                            + "[script]\nname = \"skip_tutorial.py\"\n");
                    if (f != null) {
                        Lines.set(f, "account", "pass", Lines.toml(s.token()), Lines.Style.TOML);
                        // Play adds the character played to the accounts Plutonium runs, and takes none away.
                        if (name.equalsIgnoreCase(String.valueOf(s.played()))) {
                            Lines.set(f, "account", "enabled", "true", Lines.Style.TOML);
                        }
                    }
                }
                Path settings = folder.resolve("settings.toml");
                if (!Files.exists(settings) && Files.isRegularFile(install.resolve("settings.toml"))) {
                    Files.copy(install.resolve("settings.toml"), settings);
                }
                Lines.set(settings, "server", "address", Lines.toml(HOST + ":" + s.port()), Lines.Style.TOML);
                Path data = install.resolve("data");
                if (Files.isDirectory(data)) {
                    Lines.writePrivate(data.resolve("RSA.json"), "{\"Exponent\":\"" + s.rsaExponent() + "\",\"Modulus\":\""
                            + s.rsaModulus() + "\"}\n");
                }
            }
            case "rsc-c" -> {
                Path options = folder.resolve("options.ini");
                Lines.set(options, null, "password", s.token(), Lines.Style.INI);
                if (s.played() != null) {
                    Lines.set(options, null, "username", s.played(), Lines.Style.INI);
                }
                Lines.set(options, null, "last_world", "0", Lines.Style.INI);
                Lines.writePrivate(folder.resolve("worlds.cfg"), "FastRSC " + HOST + " " + s.port() + " "
                        + rscHex(s.rsaExponent()) + " " + rscHex(s.rsaModulus()) + "\n");
            }
            case "java" -> cache(folder, s.port());
            default -> {
                // a form this launcher does not know: its files are the user's alone
            }
        }
        token(form, folder, s.token());
    }

    /**
     * A key's number in hexadecimal as rsc-c reads it: whole 32-bit words, zeros before
     * ({@code clients/rsc-c/src/lib/rsa/rsa-tiny.c}'s {@code rsa_hex_fits} refuses any other length).
     */
    static String rscHex(BigInteger n) {
        String hex = n.toString(16);
        return "0".repeat((8 - hex.length() % 8) % 8) + hex;
    }

    /** The Java client's server, which IdleRSC reads as well: {@code Cache/ip.txt} and {@code Cache/port.txt}. */
    private static void cache(Path folder, int port) throws IOException {
        Path cache = Files.createDirectories(folder.resolve("Cache"));
        Files.writeString(cache.resolve("ip.txt"), HOST + "\n", StandardCharsets.UTF_8);
        Files.writeString(cache.resolve("port.txt"), port + "\n", StandardCharsets.UTF_8);
    }

    /**
     * The token as the password of every account file of {@code form} in {@code folder}, the files there and nothing
     * else: a Regenerate.
     */
    static void token(String form, Path folder, String token) throws IOException {
        if (form == null || !Files.isDirectory(folder)) {
            return;
        }
        switch (form) {
            case "idlersc", "apos", "plutonium" -> {
                Path dir = folder.resolve("accounts");
                if (!Files.isDirectory(dir)) {
                    return;
                }
                String ext = form.equals("plutonium") ? "*.toml" : "*.properties";
                try (DirectoryStream<Path> d = Files.newDirectoryStream(dir, ext)) {
                    for (Path f : d) {
                        switch (form) {
                            case "idlersc" -> Lines.set(f, null, "account-password", token, Lines.Style.PROPERTIES);
                            case "apos" -> Lines.set(f, null, "password", token, Lines.Style.PROPERTIES);
                            default -> Lines.set(f, "account", "pass", Lines.toml(token), Lines.Style.TOML);
                        }
                    }
                }
            }
            case "rsc-c" -> {
                if (Files.isRegularFile(folder.resolve("options.ini"))) {
                    Lines.set(folder.resolve("options.ini"), null, "password", token, Lines.Style.INI);
                }
            }
            default -> {
                // no token in its files
            }
        }
    }

    /**
     * The token in every client's account files of {@code release}'s, in their folders in each realm's folder under
     * {@code folders} ({@link Places#folders(String)}): a Regenerate. A folder there that is no realm's holds no
     * client's folder, so is left alone.
     */
    static void tokenEverywhere(Release release, Path folders, String token) throws IOException {
        if (release == null || !Files.isDirectory(folders)) {
            return;
        }
        try (DirectoryStream<Path> realms = Files.newDirectoryStream(folders, Files::isDirectory)) {
            for (Path realm : realms) {
                for (Release.Client c : release.clients()) {
                    if (c.folder() != null) {
                        token(c.accounts(), realm.resolve(c.folder()), token);
                    }
                }
            }
        }
    }

    /**
     * The name of {@code name}'s account file in {@code folder}'s {@code accounts}, without its {@code ext}, as the
     * folder has it: the file of that name whatever its case; null for none.
     */
    static String accountFile(Path folder, String name, String ext) throws IOException {
        Path dir = folder.resolve("accounts");
        if (!Characters.nameable(name) || !Files.isDirectory(dir)) {
            return null;
        }
        if (Files.isRegularFile(dir.resolve(name + ext))) {
            return name;
        }
        try (DirectoryStream<Path> d = Files.newDirectoryStream(dir, "*" + ext)) {
            for (Path f : d) {
                String file = f.getFileName().toString();
                String stem = file.substring(0, file.length() - ext.length());
                if (stem.equalsIgnoreCase(name) && Files.isRegularFile(f)) {
                    return stem;
                }
            }
        }
        return null;
    }

    /** {@code accounts/<name><ext>}, written with {@code text} when missing; null for a name no file takes. */
    private static Path account(Path folder, String name, String ext, String text) throws IOException {
        if (!Characters.nameable(name)) {
            return null;
        }
        Path dir = Files.createDirectories(folder.resolve("accounts"));
        Path file = dir.resolve(name + ext);
        if (!Files.exists(file)) {
            Lines.writePrivate(file, "# Written by the FastRSC launcher for you to edit; it keeps the password and the"
                    + " server lines.\n" + text);
        }
        return file;
    }

    /** One setting's line in a client's file. */
    static final class Lines {

        private Lines() {}

        enum Style { PROPERTIES, TOML, INI }

        static String toml(String s) {
            return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\"";
        }

        /**
         * {@code key}'s line in {@code file} (under {@code [section]} for a TOML file, null for none) made {@code value}:
         * the line it is on rewritten, else one added (at the section's end, the section made at the file's end where it
         * has none), ending as the file's first line does. Every other byte of the file is kept. The file is the owner's
         * alone where the system has modes, as it holds the token.
         */
        static void set(Path file, String section, String key, String value, Style style) throws IOException {
            if (value.indexOf('\n') >= 0 || value.indexOf('\r') >= 0) {
                throw new IllegalArgumentException("a setting's value holds a line break");
            }
            List<String> lines = new ArrayList<>();
            List<String> ends = new ArrayList<>();
            if (Files.isRegularFile(file)) {
                split(Files.readString(file, StandardCharsets.UTF_8), lines, ends);
            }
            String eol = ends.stream().filter(e -> !e.isEmpty()).findFirst().orElse("\n");
            String line = style == Style.PROPERTIES ? key + "=" + value : key + " = " + value;
            String in = null;
            int sectionEnd = section == null ? lines.size() : -1;
            boolean done = false;
            for (int i = 0; i < lines.size(); i++) {
                String l = lines.get(i).strip();
                if (style == Style.TOML && l.startsWith("[")) {
                    if (section != null && section.equals(in) && sectionEnd < 0) {
                        sectionEnd = i;
                    }
                    in = l.replaceAll("^\\[+|\\]+.*$", "").strip();
                    continue;
                }
                if (l.startsWith("#") || l.startsWith(";") || l.startsWith("!")) {
                    continue;
                }
                int eq = style == Style.PROPERTIES ? firstOf(l, "=:") : l.indexOf('=');
                if (eq <= 0 || !l.substring(0, eq).strip().toLowerCase(Locale.ROOT).equals(key.toLowerCase(Locale.ROOT))) {
                    continue;
                }
                if (style == Style.TOML && !java.util.Objects.equals(section, in)) {
                    continue;
                }
                if (!done) {
                    lines.set(i, line);
                    done = true;
                }
            }
            if (!done) {
                if (section != null && sectionEnd < 0 && !section.equals(in)) {
                    if (!lines.isEmpty() && !lines.get(lines.size() - 1).isBlank()) {
                        add(lines, ends, lines.size(), "", eol);
                    }
                    add(lines, ends, lines.size(), "[" + section + "]", eol);
                    add(lines, ends, lines.size(), line, eol);
                } else {
                    int at = sectionEnd < 0 ? lines.size() : sectionEnd;
                    while (section != null && at > 0 && lines.get(at - 1).isBlank()) {
                        at--;
                    }
                    add(lines, ends, at, line, eol);
                }
            }
            StringBuilder text = new StringBuilder();
            for (int i = 0; i < lines.size(); i++) {
                text.append(lines.get(i)).append(ends.get(i));
            }
            writePrivate(file, text.toString());
        }

        /** {@code text}'s lines into {@code lines}, each one's line break (none for a last without) into {@code ends}. */
        private static void split(String text, List<String> lines, List<String> ends) {
            int start = 0;
            for (int i = 0; i < text.length(); i++) {
                char c = text.charAt(i);
                if (c == '\n' || c == '\r') {
                    int end = c == '\r' && i + 1 < text.length() && text.charAt(i + 1) == '\n' ? i + 2 : i + 1;
                    lines.add(text.substring(start, i));
                    ends.add(text.substring(i, end));
                    start = end;
                    i = end - 1;
                }
            }
            if (start < text.length()) {
                lines.add(text.substring(start));
                ends.add("");
            }
        }

        /** {@code text} as line {@code at}, ending {@code eol}; the line before it given an ending where it had none. */
        private static void add(List<String> lines, List<String> ends, int at, String text, String eol) {
            if (at > 0 && ends.get(at - 1).isEmpty()) {
                ends.set(at - 1, eol);
            }
            lines.add(at, text);
            ends.add(at, eol);
        }

        private static int firstOf(String s, String chars) {
            for (int i = 0; i < s.length(); i++) {
                if (chars.indexOf(s.charAt(i)) >= 0) {
                    return i;
                }
            }
            return -1;
        }

        /** {@code text} over {@code file} at once, only its owner reading it where the system has modes. */
        static void writePrivate(Path file, String text) throws IOException {
            Path dir = file.toAbsolutePath().getParent();
            Files.createDirectories(dir);
            Path tmp = Files.createTempFile(dir, ".fastrsc", ".tmp");
            try {
                if (Files.getFileStore(tmp).supportsFileAttributeView("posix")) {
                    Files.setPosixFilePermissions(tmp, PosixFilePermissions.fromString("rw-------"));
                }
                Files.writeString(tmp, text, StandardCharsets.UTF_8);
                try {
                    Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                    Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
                }
            } finally {
                Files.deleteIfExists(tmp);
            }
        }
    }
}
