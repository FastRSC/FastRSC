package openrsc.bot.api;

import java.util.AbstractList;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

public record Messages(List<ServerMessage> last, List<ServerMessage> thisTick, int lastTick, int lastServerLineTick) {

    private static final String GLOBAL_CHAT = "Global$@ora@[";

    public static boolean fromAPlayer(ServerMessage line) {
        return (line.sender() != null && !line.sender().isEmpty()) || globalChat(line);
    }

    /**
     * Whether {@code line} is another player's global chat, which the server sends every listener as a sender-less
     * line: an optional colour code, then {@code Global$@ora@[}.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/world/World.java#L1114-L1149">World.formatGlobalQuestMessage</a>
     */
    public static boolean globalChat(ServerMessage line) {
        String text = line.text();
        if (text == null || (line.sender() != null && !line.sender().isEmpty())) {
            return false;
        }
        int from = text.length() > 4 && text.charAt(0) == '@' && text.charAt(4) == '@' ? 5 : 0;
        return text.startsWith(GLOBAL_CHAT, from);
    }

    public static boolean breathedOn(List<String> thisTick) {
        for (String m : thisTick) {
            if (m != null && m.startsWith("The dragon breathes fire at you")) {
                return true;
            }
        }
        return false;
    }

    public List<String> thisTickText() {
        return texts(thisTick);
    }

    public List<String> lastText() {
        return texts(last);
    }

    private static List<String> texts(List<ServerMessage> lines) {
        if (lines.isEmpty()) {
            return List.of();
        }
        return new AbstractList<>() {
            @Override
            public String get(int index) {
                return lines.get(index).text();
            }

            @Override
            public int size() {
                return lines.size();
            }
        };
    }

    public int ticksSince(int nowTick) {
        return lastTick == Integer.MIN_VALUE ? Integer.MAX_VALUE : nowTick - lastTick;
    }

    public int ticksSinceServerLine(int nowTick) {
        return lastServerLineTick == Integer.MIN_VALUE ? Integer.MAX_VALUE : nowTick - lastServerLineTick;
    }

    public List<String> thisTickServerText() {
        List<String> out = new ArrayList<>(thisTick.size());
        for (ServerMessage m : thisTick) {
            if (!fromAPlayer(m)) {
                out.add(m.text());
            }
        }
        return out;
    }

    public boolean saidRecently(String needle, int nowTick, int withinTicks) {
        if (ticksSince(nowTick) > withinTicks) {
            return false;
        }
        String n = needle.toLowerCase(Locale.ROOT);
        for (ServerMessage m : last) {
            if (m.text().toLowerCase(Locale.ROOT).contains(n)) {
                return true;
            }
        }
        return false;
    }
}
