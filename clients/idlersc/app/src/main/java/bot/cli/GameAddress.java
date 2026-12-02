package bot.cli;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/**
 * A game server's address as {@code --server-address} and the launcher give it, parsed once by
 * {@link URI}: a {@code ws://} or {@code wss://} URL, which the client opens as a WebSocket and
 * which names its own port, or {@code tcp://host:port}; no user, query or fragment. It becomes the
 * client's {@code Cache/ip.txt} and {@code Cache/port.txt}.
 */
public final class GameAddress {

  /** What {@code Cache/ip.txt} holds: the URL itself, or the TCP host. */
  public final String ip;

  /** What {@code Cache/port.txt} holds: the TCP port, or 0 for a URL. */
  public final int port;

  /** The host connected to, as {@link URI#getHost} gives it (an IPv6 literal in brackets). */
  public final String host;

  /** Whether the address is {@code wss://}. */
  public final boolean tls;

  private GameAddress(String ip, int port, String host, boolean tls) {
    this.ip = ip;
    this.port = port;
    this.host = host;
    this.tls = tls;
  }

  public static GameAddress parse(String address) {
    String a = address.trim();
    URI u;
    try {
      u = new URI(a);
    } catch (URISyntaxException e) {
      throw refused(address);
    }
    String scheme = u.getScheme() == null ? "" : u.getScheme().toLowerCase(Locale.ROOT);
    boolean tcp = scheme.equals("tcp");
    if (!tcp && !scheme.equals("ws") && !scheme.equals("wss")) throw refused(address);
    if (u.getHost() == null
        || u.getRawUserInfo() != null
        || u.getRawQuery() != null
        || u.getRawFragment() != null
        || u.getPort() > 65535) throw refused(address);
    if (!tcp) return new GameAddress(a, 0, u.getHost(), scheme.equals("wss"));
    if (u.getPort() <= 0 || !u.getRawPath().isEmpty() && !u.getRawPath().equals("/"))
      throw refused(address);
    return new GameAddress(u.getHost(), u.getPort(), u.getHost(), false);
  }

  private static IllegalArgumentException refused(String address) {
    return new IllegalArgumentException(
        "not a server address (ws://, wss:// or tcp://host:port): " + address);
  }
}
