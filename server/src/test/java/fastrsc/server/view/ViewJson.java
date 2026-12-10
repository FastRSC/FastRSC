package fastrsc.server.view;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A player's {@link PlayerView} as the owner streams' golden files hold it (docs/2026-11-24-world-map.md §7.5): itself,
 * its players and NPCs in list order, a player's name where its look was sent, and the ground items, scenery and
 * boundaries it holds, those sorted, each as the client was sent it (ids past the family's limits left out, a scenery's
 * direction for the custom client alone). Tiles are absolute. A deliberate deviation (design §2, D-map-link).
 */
public final class ViewJson {

    private ViewJson() {}

    public static Map<String, Object> of(Player p) {
        PlayerView v = p.view;
        ClientProfile profile = p.profile;
        Codecs.StreamLayout l = Codecs.streamLayout(profile.family());
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("self", List.of(p.index, p.x, p.y, p.sprite));
        List<Object> players = new ArrayList<>();
        for (int i = 0; i < v.players.size(); i++) {
            Player o = v.players.get(i);
            if (o != null) {
                Map<String, Object> e = new LinkedHashMap<>();
                e.put("at", List.of(v.players.indexAt(i), o.x, o.y, o.sprite));
                e.put("name", v.players.knownAt(i) != LocalPlayers.UNKNOWN ? o.username : null);
                players.add(e);
            }
        }
        out.put("players", players);
        List<Object> npcs = new ArrayList<>();
        for (int i = 0; i < v.npcs.size(); i++) {
            Npc n = v.npcs.get(i);
            if (n != null) {
                npcs.add(List.of(profile.npcIndex(v.npcs.indexAt(i)), n.x, n.y, n.sprite, n.id));
            }
        }
        out.put("npcs", npcs);
        List<List<Integer>> items = new ArrayList<>();
        for (int i = 0; i < v.items.size(); i++) {
            GroundItem g = v.items.get(i);
            if (g != null && within(l.maxItem(), g.id)) {
                items.add(List.of(g.x, g.y, g.id));
            }
        }
        out.put("items", sorted(items));
        boolean custom = l.view() == Codecs.VIEW_CUSTOM;
        List<List<Integer>> scenery = new ArrayList<>();
        for (int i = 0; i < v.objects.size(); i++) {
            WorldObject w = v.objects.get(i);
            int id = w == null ? 0 : ViewUpdater.retroRock(p, w);
            if (w != null && within(l.maxScenery(), id)) {
                scenery.add(custom ? List.of(w.x(), w.y(), id, w.direction()) : List.of(w.x(), w.y(), id));
            }
        }
        out.put("scenery", sorted(scenery));
        List<List<Integer>> walls = new ArrayList<>();
        for (int i = 0; i < v.walls.size(); i++) {
            WorldObject w = v.walls.get(i);
            if (w != null && within(l.maxBoundary(), w.id())) {
                walls.add(List.of(w.x(), w.y(), w.id(), w.direction()));
            }
        }
        out.put("boundaries", sorted(walls));
        return out;
    }

    private static boolean within(int max, int id) {
        return max < 0 || id <= max;
    }

    private static List<List<Integer>> sorted(List<List<Integer>> rows) {
        Comparator<List<Integer>> c = (a, b) -> {
            for (int i = 0; i < Math.min(a.size(), b.size()); i++) {
                int d = Integer.compare(a.get(i), b.get(i));
                if (d != 0) {
                    return d;
                }
            }
            return Integer.compare(a.size(), b.size());
        };
        rows.sort(c);
        return rows;
    }
}
