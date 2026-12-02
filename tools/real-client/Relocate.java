import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;

/**
 * Moves an offline character in a bench's database (docs/real-client.md), for a client whose player is logged out
 * where its login would crash it: fastrsc's offline {@code ::tele <player> x y} is not built
 * ({@code GameDatabase.updatePlayerLocation}).
 *
 * <pre>
 * java -cp load/build/libs/fastrsc-load.jar tools/real-client/Relocate.java &lt;jdbc url&gt; &lt;username&gt; &lt;x&gt; &lt;y&gt;
 * </pre>
 *
 * A {@code jdbc:postgresql:} url is a fastrsc deployment's store ({@code authentic.properties}' {@code database.url});
 * a {@code jdbc:mariadb:} or {@code jdbc:mysql:} one is the reference's upstream schema, whose {@code players} row
 * holds the position.
 */
public class Relocate {
    public static void main(String[] args) throws Exception {
        String url = args[0];
        String user = args[1];
        int x = Integer.parseInt(args[2]);
        int y = Integer.parseInt(args[3]);
        String sql = url.startsWith("jdbc:postgresql:")
                ? "UPDATE characters c SET x = ?, y = ? FROM accounts a WHERE a.id = c.account_id AND lower(a.username) = lower(?)"
                : "UPDATE players SET x = ?, y = ? WHERE lower(username) = lower(?)";
        // The load jar's service files name one driver only; the other is loaded by name.
        Class.forName(url.startsWith("jdbc:postgresql:") ? "org.postgresql.Driver" : "com.mysql.cj.jdbc.Driver");
        try (Connection c = DriverManager.getConnection(url); PreparedStatement p = c.prepareStatement(sql)) {
            p.setInt(1, x);
            p.setInt(2, y);
            p.setString(3, user);
            System.out.println(p.executeUpdate() + " row(s) moved");
        }
    }
}
