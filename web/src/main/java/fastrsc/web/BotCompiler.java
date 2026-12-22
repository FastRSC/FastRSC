package fastrsc.web;

import fastrsc.backbone.admin.HostedRefused;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The bot-lang compiler as the website runs it for a hosted bot's assign (docs/hosted-engine.md §12.2): {@code
 * bot-lang-compile} in a process of its own for each compile, given the user's files and the entry on its standard input,
 * at most so many at once and one a user (a compile past them is refused as {@link HostedRefused#COMPILER}, a user's
 * second as 429 {@code rate_limited}), each killed past its seconds and held to its heap ({@code --memory-mib}, which
 * the compiler counts and past which it exits {@link #EXIT_MEMORY}) and its CPU seconds ({@code --cpu-seconds}), its
 * request at most {@link #REQUEST_MOST} bytes and its answer read up to {@link #ANSWER_MOST}. A compile past its time or
 * memory is the script's error (422 {@code compile}). A deliberate deviation (design §2, D-hosted-engine).
 */
final class BotCompiler {

    /** The most bytes of a compile's answer. */
    static final int ANSWER_MOST = 64 << 20;
    /** The most bytes of a request, as the compiler reads them. */
    static final int REQUEST_MOST = 8 << 20;
    /** The compiler's exit past its memory. */
    static final int EXIT_MEMORY = 3;
    /** The exit of a process the kernel ended past its CPU time: 128 and SIGXCPU, or SIGKILL past the hard limit. */
    private static final int EXIT_XCPU = 128 + 24;
    private static final int EXIT_KILLED = 128 + 9;

    /** A script compiled: its IR, what its bot cares about, and the files its code is in, its entry's first. */
    record Compiled(String ir, int interests, List<String> files) {}

    /** An error of a script, at its code in UTF-16 units, as the lab's compiler marks them. */
    record Error(String file, int at, int end, String message) {}

    private final SiteSettings.Hosted settings;
    private final Semaphore slots;
    private final Set<Long> compiling = ConcurrentHashMap.newKeySet();
    private final ObjectMapper mapper = JsonMapper.builder().build();

    BotCompiler(SiteSettings.Hosted settings) {
        this.settings = settings;
        this.slots = new Semaphore(settings.atOnce());
    }

    /**
     * User {@code user}'s {@code files} compiled from {@code entry}; refused as {@link HostedRefused#COMPILE} with its
     * errors, past its time or its memory; as 429 {@code rate_limited} while another of the user's runs; as 413 {@code
     * too_big} past {@link #REQUEST_MOST}; and as {@link HostedRefused#COMPILER} with no compiler set, every slot taken,
     * or a compiler that failed.
     */
    Compiled compile(long user, Map<String, String> files, String entry) {
        Path compiler = settings.compiler();
        if (compiler == null) {
            throw unavailable("this site compiles no bots: site.bot_compiler is not set");
        }
        byte[] request = mapper.writeValueAsBytes(Map.of("files", files, "entry", entry));
        if (request.length > REQUEST_MOST) {
            throw new HostedRefused(413, HostedRefused.TOO_BIG, "the files are more than " + REQUEST_MOST + " bytes to compile");
        }
        if (!compiling.add(user)) {
            throw new HostedRefused(429, "rate_limited", "a compile of yours is running: try again once it is done");
        }
        try {
            if (!slots.tryAcquire()) {
                throw unavailable("the compiler is busy: try again shortly");
            }
            try {
                return answer(run(compiler, request, entry), entry);
            } finally {
                slots.release();
            }
        } finally {
            compiling.remove(user);
        }
    }

    private byte[] run(Path compiler, byte[] request, String entry) {
        Process p;
        try {
            p = new ProcessBuilder(compiler.toString(), "--memory-mib", Integer.toString(settings.mib()), "--cpu-seconds",
                    Integer.toString(settings.seconds())).redirectError(ProcessBuilder.Redirect.DISCARD).start();
        } catch (IOException e) {
            throw unavailable("the compiler did not start: " + e.getMessage());
        }
        try {
            Future<byte[]> out = java.util.concurrent.CompletableFuture.supplyAsync(() -> readAll(p.getInputStream()),
                    Thread::startVirtualThread);
            try (OutputStream in = p.getOutputStream()) {
                in.write(request);
            } catch (IOException e) {
                // A compiler that ended before reading its request: its exit says why.
            }
            byte[] answer = out.get(settings.seconds(), TimeUnit.SECONDS);
            if (!p.waitFor(settings.seconds(), TimeUnit.SECONDS)) {
                throw tooLong(entry);
            }
            int exit = p.exitValue();
            if (exit == EXIT_MEMORY) {
                throw scriptError(entry, "The script needs more than " + settings.mib() + " MiB to compile.");
            }
            if (exit == EXIT_XCPU || exit == EXIT_KILLED) {
                throw tooLong(entry);
            }
            if (exit != 0 || answer == null) {
                throw unavailable("the compiler failed (exit " + exit + ")");
            }
            return answer;
        } catch (TimeoutException e) {
            throw tooLong(entry);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw unavailable("the compile was interrupted");
        } catch (ExecutionException e) {
            throw unavailable("the compiler's answer was not read: " + e.getCause());
        } finally {
            p.destroyForcibly();
        }
    }

    /** The process's answer, null past {@link #ANSWER_MOST} bytes. */
    private static byte[] readAll(InputStream in) {
        try (in) {
            byte[] b = in.readNBytes(ANSWER_MOST + 1);
            return b.length > ANSWER_MOST ? null : b;
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }

    private Compiled answer(byte[] bytes, String entry) {
        JsonNode a = mapper.readTree(new String(bytes, StandardCharsets.UTF_8));
        if (a.has("errors")) {
            List<Map<String, Object>> errors = new ArrayList<>();
            for (JsonNode e : a.get("errors")) {
                errors.add(Map.of("file", e.get(0).asString(), "at", e.get(1).asInt(), "end", e.get(2).asInt(), "message", e.get(3).asString()));
            }
            throw new HostedRefused(422, HostedRefused.COMPILE, "the script does not compile: " + errors.size() + " errors",
                    Map.of("errors", errors));
        }
        List<String> files = new ArrayList<>();
        for (JsonNode f : a.get("files")) {
            files.add(f.asString());
        }
        if (files.isEmpty()) {
            files.add(entry);
        }
        return new Compiled(a.get("ir").asString(), a.get("interests").asInt(), files);
    }

    private HostedRefused tooLong(String entry) {
        return scriptError(entry, "The script takes more than " + settings.seconds() + " s to compile.");
    }

    /** A compile refused for what the script asks of the compiler, as one error of its entry. */
    private static HostedRefused scriptError(String entry, String message) {
        return new HostedRefused(422, HostedRefused.COMPILE, message,
                Map.of("errors", List.of(Map.of("file", entry, "at", 0, "end", 0, "message", message))));
    }

    private static HostedRefused unavailable(String message) {
        return new HostedRefused(503, HostedRefused.COMPILER, message);
    }
}
