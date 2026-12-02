package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.Socket;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Logins past {@code max_logins_per_server_per_tick} wait for the next pass and are answered, a
 * deliberate deviation (design §2, U28), as the conf's comment on the key says they do (preservation.conf:30). Upstream's pass drops them
 * unanswered (LoginExecutor.java:64-69, :131-137). On a live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LoginCapLiveTest {

    private static final int LOGINS = 5;

    @Test
    void everyLoginOfAStormIsAnswered(@TempDir Path dir) throws Exception {
        LiveWorld.Character[] characters = new LiveWorld.Character[LOGINS];
        for (int i = 0; i < LOGINS; i++) {
            characters[i] = new LiveWorld.Character("storm" + i, 10, 120 + i, 648);
        }
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("max_logins_per_server_per_tick", "1",
                "max_logins_per_second", "1000", "max_connections_per_second", "1000"), characters)) {
            List<Socket> sockets = new ArrayList<>();
            try {
                for (int i = 0; i < LOGINS; i++) {
                    sockets.add(live.connect());
                }
                for (int i = 0; i < LOGINS; i++) {
                    sockets.get(i).getOutputStream().write(live.loginFrame("storm" + i));
                    sockets.get(i).getOutputStream().flush();
                }
                for (int i = 0; i < LOGINS; i++) {
                    sockets.get(i).setSoTimeout(10_000);
                    int answer = sockets.get(i).getInputStream().read();
                    assertTrue(answer >= 0 && (answer & 0x40) != 0, "storm" + i + " answered a success: " + answer);
                }
            } finally {
                for (Socket s : sockets) {
                    s.close();
                }
            }
        }
    }
}
