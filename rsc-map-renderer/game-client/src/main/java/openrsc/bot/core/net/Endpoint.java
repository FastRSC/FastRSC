package openrsc.bot.core.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import openrsc.botlink.Channel;

/**
 * The byte stream a {@link Connection} reads and writes: a socket of its own, or a channel of a bot link. Its output
 * is flushed after each packet.
 */
public interface Endpoint {

    InputStream in() throws IOException;

    OutputStream out() throws IOException;

    /** The local port; -1 where there is none of its own (a WebSocket link's channel). */
    int localPort();

    /** The port of the server it reached. */
    int serverPort();

    /** How long a read blocks before it throws {@link java.net.SocketTimeoutException}; 0 for ever. */
    void readTimeout(int ms) throws IOException;

    void close();

    static Endpoint of(Socket socket) {
        return new Endpoint() {
            @Override
            public InputStream in() throws IOException {
                return socket.getInputStream();
            }

            @Override
            public OutputStream out() throws IOException {
                return socket.getOutputStream();
            }

            @Override
            public int localPort() {
                return socket.getLocalPort();
            }

            @Override
            public int serverPort() {
                return socket.getPort();
            }

            @Override
            public void readTimeout(int ms) throws IOException {
                socket.setSoTimeout(ms);
            }

            @Override
            public void close() {
                try {
                    socket.close();
                } catch (IOException ignored) {
                    // a broken socket's close is what close is for
                }
            }
        };
    }

    /** A bot link's channel: closing it is a lost connection on the server, which holds the player for a reattach. */
    static Endpoint of(Channel channel) {
        return new Endpoint() {
            @Override
            public InputStream in() {
                return channel.in();
            }

            @Override
            public OutputStream out() {
                return channel.out();
            }

            @Override
            public int localPort() {
                return channel.link().localPort();
            }

            @Override
            public int serverPort() {
                return channel.link().remotePort();
            }

            @Override
            public void readTimeout(int ms) {
                channel.readTimeout(ms);
            }

            @Override
            public void close() {
                channel.close();
            }
        };
    }
}
