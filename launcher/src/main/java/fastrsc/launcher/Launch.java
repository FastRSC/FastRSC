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
import java.util.Map;

/**
 * A client started (docs/launcher-tunnel.md §8): its jar on a Java runtime, or its executable, in its folder of the
 * user's ({@link #folder}). It finds the realm's port on this machine and the machine token, its password, in its own
 * files ({@link ClientConfigs}), or the token's file by {@code FASTRSC_TOKEN_FILE}; the website's session token never
 * leaves the launcher.
 */
final class Launch {

    private Launch() {}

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
        return cmd;
    }

    /**
     * The folder {@code client} installed in {@code dir} runs in for {@code account} when it has no folder of the user's
     * ({@link #folder}), in which it runs, as its run script does, its sessions sharing what they write there (IdleRSC's
     * {@code Cache}) as upstream's sessions run from one folder do: the install's, or one of the account's own under
     * {@code instances}, made if it is not there.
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
     * the machine token's file and the {@code character} played ({@link #CHARACTER}, {@link #played}), to log in as at
     * once ({@link #AUTOLOGIN}), its output appended to {@code log}.
     */
    static Process start(Release.Client client, Path dir, Path workdir, Path java, Path folder, Path tokenFile,
            String character, Path log) throws IOException {
        Files.createDirectories(log.getParent());
        List<String> cmd = new ArrayList<>(command(client, dir, java, folder));
        cmd.addAll(played(client, folder != null ? folder : workdir, character));
        ProcessBuilder b = new ProcessBuilder(cmd)
                .directory(workdir.toFile())
                .redirectErrorStream(true)
                .redirectOutput(ProcessBuilder.Redirect.appendTo(log.toFile()));
        b.environment().put(MachineToken.ENV, tokenFile.toAbsolutePath().toString());
        if (character != null) {
            b.environment().put(CHARACTER, character);
            b.environment().put(AUTOLOGIN, "1");
        }
        Process p = b.start();
        p.getOutputStream().close();
        return p;
    }

    /**
     * The arguments that start {@code client} for {@code character}'s account file in {@code folder}, past the account
     * selector it shows at its start: IdleRSC's {@code --auto-start --account <file>} and APOS's {@code
     * --username=<file>}, each then logging in as {@link #AUTOLOGIN} has it. None for a client of no selector or a
     * character of no file there, as APOS stops at once on a {@code --username} that names none ({@code BotLoader}).
     */
    static List<String> played(Release.Client client, Path folder, String character) throws IOException {
        if (character == null || folder == null || client.accounts() == null) {
            return List.of();
        }
        return switch (client.accounts()) {
            case "idlersc" -> {
                String account = ClientConfigs.accountFile(folder, character, ".properties");
                yield account == null ? List.of() : List.of("--auto-start", "--account", account);
            }
            case "apos" -> {
                String account = ClientConfigs.accountFile(folder, character, ".properties");
                yield account == null ? List.of() : List.of("--username=" + account);
            }
            default -> List.of();
        };
    }

    /**
     * The environment variable that names the character a client was started for: the Java client and IdleRSC fill
     * their username box with it and start their Worlds choice from its file ({@code GET /worlds?character=}).
     */
    static final String CHARACTER = "FASTRSC_CHARACTER";

    /**
     * The environment variable, {@code 1}, that has a client log in as the {@link #CHARACTER} once, at its start, set by
     * Play alone: the Java client, IdleRSC, APOS and rsc-c then never log in again on their own, their auto-login and
     * their reconnect after a lost connection off for the process, so a logout or a dropped connection leaves the login
     * screen. A client started by hand, or from its run script, is not given it.
     */
    static final String AUTOLOGIN = "FASTRSC_AUTOLOGIN";

    /** The system property that tells a Java client the folder of its user's own files. */
    static final String FOLDER_PROPERTY = "fastrsc.folder";

    /** The script in a client's own folder that runs it: {@code run-<id>.cmd} on Windows, else {@code run-<id>.sh}. */
    static String runScript(Release.Client client, boolean windows) {
        return "run-" + client.id() + (windows ? ".cmd" : ".sh");
    }

    /**
     * The folder of the user's own files of {@code client}, installed in {@code dir} and run on {@code java} (a jar's),
     * made if it is not there: {@code folders/<folder>}, {@code folders} a realm's ({@link Places#folders(String)}), so
     * that the sessions of a realm share it and those of two never do; with the script that runs the install from it
     * ({@link #runScript}), the script's own folder its user's; the game data a client reads from its working folder,
     * laid out as the examples are; its account files and settings ({@link ClientConfigs}), the token as every password
     * and the realm's port as the server; and its stock scripts' sources in {@code examples/} ({@link #examples}).
     * Nothing else in it is touched, so a copy of it elsewhere runs as its own.
     */
    static Path folder(Release.Client client, Path dir, Path java, Path folders, ClientConfigs.Setup setup, boolean windows)
            throws IOException {
        Path folder = Files.createDirectories(folders.resolve(client.folder()));
        String data = DATA.get(client.accounts());
        if (data != null) {
            examples(dir.resolve(data), folder.resolve(data));
        }
        if (setup != null) {
            ClientConfigs.write(client.accounts(), folder, dir, setup);
        }
        if (client.examples() != null) {
            examples(dir.resolve(client.examples()), folder.resolve(EXAMPLES));
        }
        if (client.scripts() != null) {
            Files.createDirectories(folder.resolve(client.scripts()));
        }
        boolean jar = client.main().endsWith(".jar");
        List<String> program = command(client, dir, java);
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

    /**
     * The folder of game data a client of each form reads from its working folder, by its form ({@code accounts}): the
     * Java client's and IdleRSC's {@code Cache}, rsc-c's {@code cache}.
     */
    static final Map<String, String> DATA = Map.of("java", "Cache", "idlersc", "Cache", "rsc-c", "cache");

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

    /** The {@code java} of the runtime this launcher runs on; on Windows {@code javaw.exe}, which opens no console. */
    static Path ownJava() {
        String exe = Places.os(System.getProperty("os.name", "")).equals("windows") ? "javaw.exe" : "java";
        return Path.of(System.getProperty("java.home"), "bin", exe);
    }
}
