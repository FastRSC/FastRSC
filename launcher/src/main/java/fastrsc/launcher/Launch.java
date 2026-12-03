package fastrsc.launcher;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;

/**
 * A client started logged in (docs/launcher.md §5.2): its jar on a Java runtime, or its executable, in its working
 * folder (its install's, or its account's, {@link #workdir}), with {@code --launcher}; its login written to its standard input, which is then closed: {@code address=},
 * {@code account=} and {@code token=} lines, the token the launcher's session's own (docs/launcher.md §4.1). It is never on
 * the command line or in the environment; on disk only in the login file of a client the user runs ({@link #folder}).
 */
final class Launch {

    private Launch() {}

    /** The lines a client reads from its standard input. */
    static String ticket(SiteApi.Login login) {
        for (String v : List.of(login.address(), login.account(), login.token())) {
            if (v.indexOf('\n') >= 0 || v.indexOf('\r') >= 0) {
                throw new IllegalArgumentException("a login's value holds a line break");
            }
        }
        return "address=" + login.address() + "\naccount=" + login.account() + "\ntoken=" + login.token() + "\n";
    }

    /**
     * The command that starts {@code client} installed in {@code dir}, on {@code java} (else the launcher's) for a jar.
     * An executable {@code main} names its Windows build without {@code .exe}, so one name serves every system.
     */
    static List<String> command(Release.Client client, Path dir, Path java) {
        return command(client, dir, java, null);
    }

    /** As {@link #command(Release.Client, Path, Path)}, a jar's told its user's {@code folder} (null for none). */
    static List<String> command(Release.Client client, Path dir, Path java, Path folder) {
        List<String> cmd = new ArrayList<>();
        Path main = dir.resolve(client.main());
        if (client.main().endsWith(".jar")) {
            cmd.add((java == null ? ownJava() : java).toString());
            if (folder != null) {
                cmd.add("-D" + FOLDER_PROPERTY + "=" + folder);
            }
            cmd.add("-jar");
            cmd.add(main.toString());
        } else {
            Path exe = dir.resolve(client.main() + ".exe");
            cmd.add((!Files.isRegularFile(main) && Files.isRegularFile(exe) ? exe : main).toString());
        }
        cmd.add("--launcher");
        return cmd;
    }

    /**
     * The folder {@code client} installed in {@code dir} runs in for {@code account}: the install's, or one of the
     * account's own under {@code instances}, made if it is not there.
     */
    static Path workdir(Release.Client client, Path dir, Path instances, String account) throws IOException {
        if (!client.workdir().equals(Release.Client.ACCOUNT)) {
            return dir;
        }
        String folder = account.toLowerCase(java.util.Locale.ROOT).replaceAll("[^a-z0-9]", "_");
        return Files.createDirectories(instances.resolve(client.id()).resolve(folder));
    }

    /**
     * {@code client} installed in {@code dir} started in {@code workdir}, told its user's {@code folder} (null for none),
     * its output appended to {@code log}, logged in as {@code login}.
     */
    static Process start(Release.Client client, Path dir, Path workdir, Path java, Path folder, SiteApi.Login login, Path log)
            throws IOException {
        Files.createDirectories(log.getParent());
        ProcessBuilder b = new ProcessBuilder(command(client, dir, java, folder))
                .directory(workdir.toFile())
                .redirectErrorStream(true)
                .redirectOutput(ProcessBuilder.Redirect.appendTo(log.toFile()));
        Process p = b.start();
        try (OutputStream in = p.getOutputStream()) {
            in.write(ticket(login).getBytes(StandardCharsets.UTF_8));
        }
        return p;
    }

    /** The file in a client's own folder its program reads its login from when the user runs it. */
    static final String LOGIN_FILE = "fastrsc-login.txt";

    /** The system property that tells a Java client the folder of its user's own files. */
    static final String FOLDER_PROPERTY = "fastrsc.folder";

    /** The script in a client's own folder that runs it: {@code run-<id>.cmd} on Windows, else {@code run-<id>.sh}. */
    static String runScript(Release.Client client, boolean windows) {
        return "run-" + client.id() + (windows ? ".cmd" : ".sh");
    }

    /**
     * The folder of the user's own files of {@code client}, installed in {@code dir} and run on {@code java} (a jar's),
     * made if it is not there: {@code folders/<folder>}, with the script that runs the install from it ({@link
     * #runScript}), the script's own folder its user's; for a client the user runs by hand, its login file too, which
     * keeps the characters it names, {@code login}'s added, and takes {@code login}'s address and token, only its owner
     * reading it where the system has modes; and its stock scripts' sources in {@code examples/} ({@link #examples}).
     * Nothing else in it is touched, so a copy of it elsewhere runs as its own.
     */
    static Path folder(Release.Client client, Path dir, Path java, Path folders, SiteApi.Login login, boolean windows)
            throws IOException {
        Path folder = Files.createDirectories(folders.resolve(client.folder()));
        if (client.byHand()) {
            writeLogin(client, folder, login);
        }
        if (client.examples() != null) {
            examples(dir.resolve(client.examples()), folder.resolve(EXAMPLES));
        }
        boolean jar = client.main().endsWith(".jar");
        List<String> program = command(client, dir, java);
        program = program.subList(0, program.size() - 1);
        String header = "Written by the FastRSC launcher at each Play: runs " + client.name()
                + " as installed, its own files this folder's; a copy of the folder elsewhere runs as its own.";
        Path script = folder.resolve(runScript(client, windows));
        if (windows) {
            StringBuilder b = new StringBuilder("@rem " + header + "\r\n@cd /d \"%~dp0\"\r\n@\"" + program.get(0) + "\"");
            if (jar) {
                b.append(" \"-D" + FOLDER_PROPERTY + "=%~dp0.\"");
            }
            for (String arg : program.subList(1, program.size())) {
                b.append(" \"").append(arg).append('"');
            }
            Files.writeString(script, b.append(" %*\r\n"), StandardCharsets.UTF_8);
        } else {
            StringBuilder b = new StringBuilder("#!/bin/sh\n# " + header + "\ndir=$(cd \"$(dirname \"$0\")\" && pwd) || exit 1\n"
                    + "cd \"$dir\" && exec " + shell(program.get(0)));
            if (jar) {
                b.append(" \"-D" + FOLDER_PROPERTY + "=$dir\"");
            }
            for (String arg : program.subList(1, program.size())) {
                b.append(' ').append(shell(arg));
            }
            Files.writeString(script, b.append(" \"$@\"\n"), StandardCharsets.UTF_8);
            if (Files.getFileStore(script).supportsFileAttributeView("posix")) {
                Files.setPosixFilePermissions(script, PosixFilePermissions.fromString("rwxr-xr-x"));
            }
        }
        return folder;
    }

    /** The folder of a client's own folder that holds its stock scripts' sources. */
    static final String EXAMPLES = "examples";

    /** What {@link #examples} last laid out: a {@code <sha256> <path>} line a file. */
    static final String EXAMPLES_MARKER = ".fastrsc-examples";

    /**
     * The files of {@code from} laid out in {@code to}, as the release has them, without undoing the user's work: a file
     * there that the last layout wrote and the user has not changed since is replaced, or deleted where the release has
     * dropped it; a file the user changed or added is kept, and one the user changed is not replaced. What was laid out
     * is kept in {@link #EXAMPLES_MARKER}, so a layout as the last one is found at once.
     */
    static void examples(Path from, Path to) throws IOException {
        java.util.Map<String, String> now = new java.util.TreeMap<>();
        if (Files.isDirectory(from)) {
            try (java.util.stream.Stream<Path> s = Files.walk(from)) {
                for (Path f : (Iterable<Path>) s.filter(Files::isRegularFile)::iterator) {
                    now.put(from.relativize(f).toString().replace('\\', '/'), Installer.sha256(f));
                }
            }
        }
        Path marker = to.resolve(EXAMPLES_MARKER);
        java.util.Map<String, String> was = new java.util.TreeMap<>();
        if (Files.isRegularFile(marker)) {
            for (String line : Files.readAllLines(marker, StandardCharsets.UTF_8)) {
                String[] f = line.split(" ", 2);
                if (f.length == 2) {
                    was.put(f[1], f[0]);
                }
            }
        }
        if (now.equals(was)) {
            return;
        }
        Files.createDirectories(to);
        for (java.util.Map.Entry<String, String> e : was.entrySet()) {
            Path f = to.resolve(e.getKey()).normalize();
            if (!now.containsKey(e.getKey()) && f.startsWith(to) && Files.isRegularFile(f)
                    && Installer.sha256(f).equals(e.getValue())) {
                Files.delete(f);
            }
        }
        for (java.util.Map.Entry<String, String> e : now.entrySet()) {
            Path f = to.resolve(e.getKey()).normalize();
            if (!f.startsWith(to)) {
                continue;
            }
            if (Files.exists(f)) {
                String has = Installer.sha256(f);
                if (has.equals(e.getValue()) || !has.equals(was.get(e.getKey()))) {
                    continue;
                }
            }
            Files.createDirectories(f.getParent());
            Files.copy(from.resolve(e.getKey()), f, StandardCopyOption.REPLACE_EXISTING);
        }
        StringBuilder b = new StringBuilder();
        now.forEach((path, sha) -> b.append(sha).append(' ').append(path).append('\n'));
        Files.writeString(marker, b, StandardCharsets.UTF_8);
    }

    private static String shell(String arg) {
        return "'" + arg.replace("'", "'\\''") + "'";
    }

    private static void writeLogin(Release.Client client, Path folder, SiteApi.Login login) throws IOException {
        ticket(login);
        Path file = folder.resolve(LOGIN_FILE);
        LinkedHashSet<String> accounts = new LinkedHashSet<>();
        if (Files.isRegularFile(file)) {
            for (String line : Files.readAllLines(file, StandardCharsets.UTF_8)) {
                String[] kv = line.split("=", 2);
                if (kv.length == 2 && kv[0].strip().equals("account") && !kv[1].isBlank()) {
                    accounts.add(kv[1].strip());
                }
            }
        }
        accounts.add(login.account());
        StringBuilder b = new StringBuilder("# The FastRSC launcher's login for " + client.name()
                + ", written at each Play: the world's address, the session's token, and one account line a character.\n"
                + "# Anyone who can read this file can play these characters until the session is signed out.\n"
                + "address=" + login.address() + "\ntoken=" + login.token() + "\n");
        for (String a : accounts) {
            b.append("account=").append(a).append('\n');
        }
        Path tmp = Files.createTempFile(folder, ".login", ".tmp");
        try {
            if (Files.getFileStore(tmp).supportsFileAttributeView("posix")) {
                Files.setPosixFilePermissions(tmp, PosixFilePermissions.fromString("rw-------"));
            }
            Files.writeString(tmp, b, StandardCharsets.UTF_8);
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /** The {@code java} of the runtime this launcher runs on; on Windows {@code javaw.exe}, which opens no console. */
    static Path ownJava() {
        String exe = Places.os(System.getProperty("os.name", "")).equals("windows") ? "javaw.exe" : "java";
        return Path.of(System.getProperty("java.home"), "bin", exe);
    }
}
