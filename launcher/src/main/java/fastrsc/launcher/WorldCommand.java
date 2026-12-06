package fastrsc.launcher;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/**
 * {@code ::world}, typed in any client on a realm's port (docs/launcher-tunnel.md §4): the launcher answers it, and the
 * world never sees it. It sets the character's world in the port's realm for its next login, its file written as the
 * window, the API and {@code world} write it; the login it is typed in goes on where it is.
 */
final class WorldCommand {

    private WorldCommand() {}

    /**
     * Whether {@code line}, a command as the client sent it without its {@code ::}, is {@code ::world}: its first word
     * as the world's command handler splits it, any case.
     */
    static boolean is(String line) {
        int space = line.indexOf(' ');
        String name = space == -1 ? line : line.substring(0, space).trim();
        return name.toLowerCase(Locale.ROOT).equals("world");
    }

    /**
     * What answers a {@code ::world}: its game messages, and the world written, a number or {@code default}; null for
     * none.
     */
    record Answer(List<String> messages, String written) {}

    /**
     * The answer to {@code line}, a {@code ::world} of {@code character}'s on world {@code on} of {@code realm}, its file
     * written first: with a world of the realm's or {@code default}, that world set; with none, where the character is,
     * where its next login goes ({@code next}, a number or {@code default}) and the realm's worlds.
     */
    static Answer answer(String line, String character, String realm, int on, String next, Directory d, Characters files)
            throws IOException {
        int space = line.indexOf(' ');
        String rest = space == -1 ? "" : line.substring(space + 1).trim();
        if (rest.isEmpty()) {
            return new Answer(status(realm, on, next, d), null);
        }
        String arg = rest.toLowerCase(Locale.ROOT);
        if (arg.equals(Characters.DEFAULT)) {
            files.write(character, realm, Characters.DEFAULT);
            return new Answer(List.of("Log out and back in to switch to the default world"), Characters.DEFAULT);
        }
        if (!Characters.number(arg)) {
            return new Answer(List.of("::world takes a world's number or default"), null);
        }
        int n = Integer.parseInt(arg);
        if (d.world(realm, n) == null) {
            return new Answer(List.of("There is no world " + n), null);
        }
        files.write(character, realm, String.valueOf(n));
        return new Answer(List.of("Log out and back in to switch to world " + n), String.valueOf(n));
    }

    private static List<String> status(String realm, int on, String next, Directory d) {
        String where;
        if (Characters.number(next)) {
            where = "world " + Integer.parseInt(next);
        } else {
            Directory.World def = d.defaultWorld(realm);
            where = "the default world" + (def == null ? "" : " (" + def.world() + ")");
        }
        List<Directory.World> worlds = new ArrayList<>(d.worlds(realm));
        worlds.sort(Comparator.comparingInt(Directory.World::world));
        List<String> each = new ArrayList<>();
        for (Directory.World w : worlds) {
            each.add(w.world() + (!w.live() ? " (down)" : w.full() ? " (full)" : ""));
        }
        return List.of("You are on world " + on + "; your next login goes to " + where, "Worlds: " + String.join(", ", each));
    }
}
