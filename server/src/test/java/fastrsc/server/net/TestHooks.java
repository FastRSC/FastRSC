package fastrsc.server.net;

import java.net.InetAddress;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import javax.net.ssl.SSLContext;

/** A test world's hooks into a bot transport: every session token live, no certificate, no trusted proxy. */
abstract class TestHooks implements BotTransport.Hooks {

    private final Consumer<String> log;

    TestHooks(Consumer<String> log) {
        this.log = log;
    }

    @Override
    public CompletableFuture<Boolean> tokenLive(byte[] hash) {
        return CompletableFuture.completedFuture(true);
    }

    @Override
    public void log(String line) {
        log.accept(line);
    }

    @Override
    public SSLContext tls() {
        return null;
    }

    @Override
    public boolean trustedPeer(InetAddress peer) {
        return false;
    }
}
