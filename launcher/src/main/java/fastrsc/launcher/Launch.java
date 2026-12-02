package fastrsc.launcher;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * A client started logged in (docs/launcher.md §5.2): its jar on a Java runtime, or its executable, in its working
 * folder (its install's, or its account's, {@link #workdir}), with {@code --launcher}; its login written to its standard input, which is then closed: {@code address=},
 * {@code account=} and {@code token=} lines, the token the launcher's session's own (docs/launcher.md §4.1). It is never on
 * the command line, in the environment or on disk.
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
        List<String> cmd = new ArrayList<>();
        Path main = dir.resolve(client.main());
        if (client.main().endsWith(".jar")) {
            cmd.add((java == null ? ownJava() : java).toString());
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
     * {@code client} installed in {@code dir} started in {@code workdir}, its output appended to {@code log}, logged in
     * as {@code login}.
     */
    static Process start(Release.Client client, Path dir, Path workdir, Path java, SiteApi.Login login, Path log)
            throws IOException {
        Files.createDirectories(log.getParent());
        ProcessBuilder b = new ProcessBuilder(command(client, dir, java))
                .directory(workdir.toFile())
                .redirectErrorStream(true)
                .redirectOutput(ProcessBuilder.Redirect.appendTo(log.toFile()));
        Process p = b.start();
        try (OutputStream in = p.getOutputStream()) {
            in.write(ticket(login).getBytes(StandardCharsets.UTF_8));
        }
        return p;
    }

    /** The {@code java} of the runtime this launcher runs on; on Windows {@code javaw.exe}, which opens no console. */
    static Path ownJava() {
        String exe = Places.os(System.getProperty("os.name", "")).equals("windows") ? "javaw.exe" : "java";
        return Path.of(System.getProperty("java.home"), "bin", exe);
    }
}
