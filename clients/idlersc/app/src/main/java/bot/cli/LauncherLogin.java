package bot.cli;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/**
 * A login handed over by the fastrsc launcher: started with {@code --launcher}, IdleRSC reads the
 * world's address, the account's name and a login token from its standard input, a {@code
 * key=value} line each ({@code address}, {@code account}, {@code token}). It starts at once,
 * logged in with the token in the password's place, and logs in with it again after a drop. The
 * token is kept in memory only: no account file is read or written for it.
 */
public final class LauncherLogin {

  private static volatile String address;
  private static volatile String account;
  private static volatile String token;

  private LauncherLogin() {}

  /** Whether IdleRSC was started by the launcher with a login. */
  public static boolean active() {
    return account != null && token != null;
  }

  /** The server: a {@code ws://} or {@code wss://} URL, or {@code tcp://host:port}. */
  public static String address() {
    return address;
  }

  public static String account() {
    return account;
  }

  public static String token() {
    return token;
  }

  /** The launcher's lines, read from {@code in} until it closes. */
  public static void read(InputStream in) throws IOException {
    String a = null;
    String name = null;
    String secret = null;
    BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
    for (String line = r.readLine(); line != null; line = r.readLine()) {
      int eq = line.indexOf('=');
      if (eq <= 0) continue;
      String key = line.substring(0, eq).trim();
      String value = line.substring(eq + 1).trim();
      if (key.equals("address")) a = value;
      else if (key.equals("account")) name = value;
      else if (key.equals("token")) secret = value;
    }
    if (a == null || name == null || secret == null) {
      throw new IOException("the launcher's login lacks its address, account or token");
    }
    GameAddress parsed = GameAddress.parse(a);
    if (!parsed.tls && !loopback(parsed.host)) {
      throw new IOException(
          "refused: " + a + " is not wss://; only this machine is reached without TLS");
    }
    address = a;
    account = name;
    token = secret;
    orsc.LauncherLogin.activate();
  }

  /**
   * Whether {@code host}, as {@link java.net.URI#getHost} gives it, is a loopback address written
   * out: 127.x.y.z in plain decimal, or an IPv6 literal in brackets, which {@code InetAddress}
   * parses or refuses but never looks up.
   */
  static boolean loopback(String host) {
    if (host.startsWith("[") && host.endsWith("]")) {
      try {
        return java.net.InetAddress.getByName(host).isLoopbackAddress();
      } catch (java.net.UnknownHostException e) {
        return false;
      }
    }
    if (!host.matches("127(\\.(0|[1-9][0-9]{0,2})){3}")) return false;
    for (String part : host.split("\\.")) {
      if (Integer.parseInt(part) > 255) return false;
    }
    return true;
  }

  /** {@code result} made the launcher's: its account and token, started and logging in at once. */
  static void apply(ParseResult result) {
    result.setPropertiesFileName("");
    bot.Main.setUsername(account);
    result.setUsername(account);
    result.setPassword(token);
    result.setServerAddress(address);
    result.setAutoStart(true);
    result.setAutoLogin(true);
  }
}
