package fastrsc.server.net;

import java.net.InetAddress;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import javax.net.ssl.SSLContext;

/** A test world's hooks into a bot transport: every session token a sign-in's, no certificate, no trusted proxy. */
abstract class TestHooks implements BotTransport.Hooks {

    private final Consumer<String> log;

    TestHooks(Consumer<String> log) {
        this.log = log;
    }

    @Override
    public CompletableFuture<fastrsc.server.login.SessionTokens.Kind> tokenKind(byte[] hash) {
        return CompletableFuture.completedFuture(fastrsc.server.login.SessionTokens.Kind.SESSION);
    }

    /** No player to ask: the connection closed. */
    @Override
    public void logOut(Connection c) {
        c.close();
    }

    @Override
    public void log(String line) {
        log.accept(line);
    }

    @Override
    public int clientVersion() {
        return 10009;
    }

    @Override
    public byte[] mapLimits() {
        return new byte[0];
    }

    @Override
    public void onGameThread(Runnable r) {
        r.run();
    }

    @Override
    public Connection online(long hash) {
        return null;
    }

    @Override
    public void queue(Connection c, Frame f) {}

    @Override
    public SSLContext tls() {
        return null;
    }

    @Override
    public boolean trustedPeer(InetAddress peer) {
        return false;
    }
}
