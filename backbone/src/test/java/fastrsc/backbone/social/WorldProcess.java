package fastrsc.backbone.social;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * A world in a JVM of its own, against the deployment's Postgres, stepped by its parent over standard input: one command
 * a line, each answered "ok" (or "err" and why) on standard output.
 *
 * <p>Commands: {@code boundary}, {@code tick}, {@code flush}, {@code catchup}; the actions {@code login NAME},
 * {@code logout NAME}, {@code friend NAME FRIEND}, {@code pm NAME TO TEXT...}, {@code block NAME SETTING}; {@code log}
 * (its lines, each "L " and the line, then "ok"); the store's own {@code claim NAME AT}, a claim at wall-clock
 * millisecond {@code AT} of the row loaded before it ("L granted" or "L refused"), and {@code release NAME}, that
 * claim's logout save; {@code quit}.
 */
public final class WorldProcess {

    public static void main(String[] args) throws Exception {
        String url = args[0];
        int number = Integer.parseInt(args[1]);
        String name = args[2];
        String realm = args[3];
        PrintStream out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), true, StandardCharsets.UTF_8);
        try (Deployment d = Fixtures.pg(url, "world process " + number, Endpoint.Mode.STEPPED)) {
            WorldNode node = d.register(number, name, realm, false);
            SimWorld w = new SimWorld(node);
            out.println("ready " + ProcessHandle.current().pid());
            BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            Map<String, CharacterRow> claimed = new HashMap<>();
            for (String line; (line = in.readLine()) != null; ) {
                List<String> words = new ArrayList<>(List.of(line.split(" ")));
                try {
                    switch (words.get(0)) {
                        case "boundary" -> w.boundary();
                        case "tick" -> w.tick();
                        case "flush" -> w.flush();
                        case "catchup" -> w.catchUp();
                        case "login" -> w.login(words.get(1));
                        case "logout" -> w.logout(words.get(1));
                        case "friend" -> w.addFriend(words.get(1), words.get(2));
                        case "pm" -> w.message(words.get(1), words.get(2), String.join(" ", words.subList(3, words.size())));
                        case "block" -> w.blockPrivate(words.get(1), Integer.parseInt(words.get(2)));
                        case "log" -> w.log().forEach(l -> out.println("L " + l));
                        case "claim" -> {
                            CharacterRow loaded = w.store.load(words.get(1)).join().orElseThrow();
                            Thread.sleep(Math.max(0, Long.parseLong(words.get(2)) - System.currentTimeMillis()));
                            Optional<CharacterRow> got = w.store.claim(loaded).join();
                            got.ifPresent(r -> claimed.put(words.get(1), r));
                            out.println(got.isPresent() ? "L granted" : "L refused");
                        }
                        case "release" -> w.store.saveAndRelease(claimed.remove(words.get(1))).join();
                        case "quit" -> {
                            w.store.close();
                            node.close();
                            out.println("ok");
                            return;
                        }
                        default -> throw new IllegalArgumentException("unknown command " + line);
                    }
                    out.println("ok");
                } catch (RuntimeException e) {
                    out.println("err " + e);
                    e.printStackTrace();
                }
            }
        }
    }
}
