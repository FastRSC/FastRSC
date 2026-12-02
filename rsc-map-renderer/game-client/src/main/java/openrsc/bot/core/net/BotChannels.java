package openrsc.bot.core.net;

import io.netty.buffer.Unpooled;
import java.io.IOException;
import openrsc.bot.core.login.PreLoginConfigs;
import openrsc.bot.core.login.PreLoginConfigsRequest;
import openrsc.botlink.BotLink;
import openrsc.botlink.Channel;
import openrsc.botlink.LinkPool;
import openrsc.botlink.TokenFile;
import org.jetbrains.annotations.Nullable;

/**
 * Logins as channels of a fastrsc world's bot links, each account opened with its login token. An answer other than
 * OK is the login code a socket's login would have read, and opens no channel.
 */
public final class BotChannels {

    /** A login's answer: its code, and the channel's endpoint when the code is a success. */
    public record Opened(int code, @Nullable Endpoint endpoint) {}

    private final LinkPool pool;
    private final TokenFile tokens;

    public BotChannels(LinkPool pool, TokenFile tokens) {
        this.pool = pool;
        this.tokens = tokens;
    }

    public LinkPool pool() {
        return pool;
    }

    /**
     * Opens {@code username}'s channel.
     *
     * @param limits what the custom login packet carries after its uid
     * @throws IOException when the token file has none for the account, or no link could carry the open
     */
    public Opened open(String username, int clientVersion, byte[] limits) throws IOException {
        String token = tokens.token(username);
        if (token == null) {
            throw new IOException("no login token for " + username + " in the token file");
        }
        try {
            Channel c = pool.open(new BotLink.OpenRequest(clientVersion, username, token, 0L, limits));
            return new Opened(c.code(), Endpoint.of(c));
        } catch (BotLink.OpenRefused e) {
            return new Opened(e.code(), null);
        }
    }

    /** The world's configs, as its WELCOME carries them: what a configs request on a socket is answered. */
    public PreLoginConfigs configs() throws IOException {
        byte[] frame = pool.welcome().configs();
        if (frame.length < 3 || (frame[2] & 0xFF) != PreLoginConfigsRequest.OPCODE) {
            throw new IOException("WELCOME carries no configs frame (" + frame.length + " bytes)");
        }
        return PreLoginConfigs.parse(Unpooled.wrappedBuffer(frame, 3, frame.length - 3));
    }
}
