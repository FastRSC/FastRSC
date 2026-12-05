package fastrsc.content.api.content.minigame.combatodyssey;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import org.apache.commons.lang3.tuple.ImmutablePair;
import org.apache.commons.lang3.tuple.Pair;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Upstream's {@code CombatOdysseyData} (com/openrsc/server/content/minigame/combatodyssey/CombatOdysseyData.java):
 * the tiers of {@code defs/extras/CombatOdyssey.json}, loaded with the world where the odyssey is on
 * (World.java:424-426).
 */
public class CombatOdysseyData {

    private final ArrayList<Tier> tiers = new ArrayList<>();

    public CombatOdysseyData() {}

    /**
     * CombatOdysseyData.java:29-95: the first top-level array's tiers, each task numbered from 0 within its
     * tier. Upstream logs a file it cannot read and goes on with no tiers.
     */
    public void load(Path file) {
        try {
            JSONObject object = new JSONObject(new String(Files.readAllBytes(file)));
            JSONArray tierArray = object.getJSONArray(JSONObject.getNames(object)[0]);
            for (int i = 0; i < tierArray.length(); ++i) {
                JSONObject tier = tierArray.getJSONObject(i);
                int tierId = tier.getInt("tierId");
                int tierMasterId = tier.getInt("tierMasterId");
                JSONArray rewards = tier.getJSONArray("rewards");
                ArrayList<Pair<Integer, Integer>> rewardList = new ArrayList<>();
                for (int j = 0; j < rewards.length(); ++j) {
                    JSONObject reward = rewards.getJSONObject(j);
                    rewardList.add(new ImmutablePair<>(reward.getInt("itemId"), reward.getInt("amount")));
                }
                Tier coTier = new Tier(tierId, tierMasterId, rewardList);
                JSONArray tasks = tier.getJSONArray("tasks");
                int taskId = 0;
                for (int j = 0; j < tasks.length(); ++j) {
                    JSONObject task = tasks.getJSONObject(j);
                    String description = task.getString("description");
                    JSONArray npcIds = task.getJSONArray("npcIds");
                    int[] npcIdArray = new int[npcIds.length()];
                    for (int k = 0; k < npcIds.length(); ++k) {
                        npcIdArray[k] = npcIds.getInt(k);
                    }
                    int kills = task.getInt("kills");
                    JSONArray monsterInfoDialog = task.getJSONArray("monsterInfoDialog");
                    String[] dialog = new String[monsterInfoDialog.length()];
                    for (int k = 0; k < monsterInfoDialog.length(); ++k) {
                        dialog[k] = monsterInfoDialog.getString(k);
                    }
                    coTier.addTask(new Task(taskId++, description, npcIdArray, kills, dialog));
                }
                tiers.add(coTier);
            }
        } catch (IOException | RuntimeException e) {
            System.err.println("CombatOdysseyData: " + e);
        }
    }

    public ArrayList<Tier> getTiers() {
        return tiers;
    }

    /** CombatOdysseyData.java:101-107: none past the tiers. */
    public Tier getTier(int tier) {
        try {
            return tiers.get(tier);
        } catch (IndexOutOfBoundsException ex) {
            return null;
        }
    }
}
