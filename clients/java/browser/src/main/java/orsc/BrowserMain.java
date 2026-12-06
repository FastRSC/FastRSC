package orsc;

import java.util.Properties;
import orsc.multiclient.BrowserClientPort;
import orsc.net.BrowserLink;
import orsc.net.WebSocketConn;
import org.teavm.jso.JSBody;
import org.teavm.jso.JSFunctor;
import org.teavm.jso.JSObject;

/**
 * TeaVM entry point for the browser build of the OpenRSC client. Configuration comes from the
 * {@code window.OPENRSC} object — index.html resolves it from the page URL plus defaults and this
 * class just reads the fields; it does not parse the URL itself:
 * <ul>
 *   <li>{@code server} — the game-server WebSocket ({@code host:port} or a full {@code ws(s)://…}
 *       URL). Empty → the address baked into the cache ({@code ip.txt}/{@code port.txt}).</li>
 *   <li>{@code user} / {@code pass} — optional auto-login; empty → the normal login screen.</li>
 *   <li>{@code token} / {@code world} — a login token the website minted for {@code user}, and the world's number: the
 *       client logs in as {@code user} over the page's link ({@link BrowserLink}), the token sent once, in its HELLO,
 *       and never in a login packet; {@code pass} is then unused.</li>
 *   <li>{@code assets} — optional base URL for the baked {@code cache/}+{@code pack/} assets
 *       (relative to the page by default).</li>
 * </ul>
 */
public final class BrowserMain {

  private BrowserMain() {
  }

  public static void main(String[] args) {
    // What the login reports of the platform (mudclient's login: its working directory, OS and Java vendor).
    System.setProperty("user.dir", "browser");
    System.setProperty("os.name", "browser");
    System.setProperty("java.vendor", "teavm");

    // Open the Web Audio context now (it resumes on the first user gesture) so the first game sound
    // isn't dropped waiting for context setup.
    soundPlayer.init();

    String assets = cfg("assets");
    if (assets != null && !assets.isEmpty()) {
      BrowserRuntime.assetBase = assets;
    }

    String server = cfg("server");
    String user = cfg("user");
    String pass = cfg("pass");
    String token = cfg("token");

    // Resolve the server address for display/config. openSocket() connects to BrowserRuntime.serverUrl
    // when set; otherwise it builds ws(s)://host:port/ from these (ultimately the cache's ip/port).
    String host = null;
    int port = 43594;
    if (server != null && !server.isEmpty()) {
      if (server.contains("://")) {
        BrowserRuntime.serverUrl = server;
        host = urlHost(server);
        int up = urlPort(server);
        if (up > 0) {
          port = up;
        }
      } else {
        int colon = server.lastIndexOf(':');
        if (colon > 0) {
          host = server.substring(0, colon);
          port = Integer.parseInt(server.substring(colon + 1));
        } else {
          host = server;
        }
        BrowserRuntime.serverUrl = WebSocketConn.serverUrl(host, port);
      }
    }

    // This client's own defaults (Config.F_BROWSER_CLIENT): roofs hidden, and the option to show them offered even where
    // the server does not say to.
    Config.F_BROWSER_CLIENT = true;
    Config.C_HIDE_ROOFS = true;
    Config.S_SHOW_ROOF_TOGGLE = true;

    Properties p = new Properties();
    if (host != null && !host.isEmpty()) {
      p.setProperty("SERVER_IP", host);
      Config.SERVER_IP = host;
    }
    p.setProperty("SERVER_PORT", String.valueOf(port));
    p.setProperty("SERVER_NAME", "OpenRSC");
    Config.updateServerConfiguration(p);
    Config.SERVER_PORT = port;
    Config.MEMBER_WORLD = true;

    if (token != null && !token.isEmpty() && BrowserRuntime.serverUrl != null) {
      String world = cfg("world");
      BrowserLink.start(BrowserRuntime.serverUrl, token, world != null ? Integer.parseInt(world) : 0);
      pass = "";
    }

    BrowserClientPort clientPort = new BrowserClientPort();
    mudclient client = new mudclient(clientPort);
    // The launcher (ORSCApplet.init) wires the packet handler before starting the loop; getServerConfig
    // uses it immediately, so it must exist before startMainThread().
    client.packetHandler = new PacketHandler(client);
    clientPort.attach(client);
    askBeforeLeaving(client::inGame);
    tellPlaying(() -> client.inGame() && client.localPlayer.accountName != null ? client.localPlayer.accountName : "");
    if (user != null && !user.isEmpty() && (BrowserLink.active() || pass != null && !pass.isEmpty())) {
      client.pendingAutoLoginUser = user;
      client.pendingAutoLoginPass = pass != null ? pass : "";
    }
    client.startMainThread();
  }

  @JSFunctor
  interface Playing extends JSObject {
    boolean playing();
  }

  /**
   * While {@code f} says a character is logged in, leaving or closing the page asks first, with the browser's own
   * prompt; on the login and loading screens it does not.
   */
  @JSBody(params = {"f"}, script = "window.addEventListener('beforeunload', function (e) {"
      + " if (f()) { e.preventDefault(); e.returnValue = ''; } });")
  private static native void askBeforeLeaving(Playing f);

  @JSFunctor
  interface PlayingName extends JSObject {
    String name();
  }

  /**
   * Tells the page the client is framed in which character {@code f} says is logged in, its name as the game shows it,
   * or "" for none, each time that changes ({@code {rscPlaying}}, to the page's own origin alone): the page titles
   * itself by it.
   */
  @JSBody(params = {"f"}, script = "if (!window.parent || window.parent === window) return; var last = '';"
      + " setInterval(function () { var n = String(f()); if (n === last) return; last = n;"
      + " try { window.parent.postMessage({rscPlaying: n}, window.location.origin); } catch (e) {} }, 250);")
  private static native void tellPlaying(PlayingName f);

  /** A field of the page's {@code window.OPENRSC} config object (set by index.html), or null. */
  @JSBody(params = {"key"}, script =
      "return (typeof window !== 'undefined' && window.OPENRSC && window.OPENRSC[key] != null) "
          + "? String(window.OPENRSC[key]) : null;")
  private static native String cfg(String key);

  @JSBody(params = {"u"}, script = "try { return new URL(u).hostname; } catch (e) { return ''; }")
  private static native String urlHost(String u);

  @JSBody(params = {"u"}, script = "try { var p = new URL(u).port; return p ? parseInt(p, 10) : 0; } catch (e) { return 0; }")
  private static native int urlPort(String u);
}
