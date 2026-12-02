package fastrsc.world.defs;

import java.util.List;

/**
 * An NPC definition, as {@code external/NPCDef.java} holds it after loading. Components are named
 * after upstream's fields; {@code drops} is not here, since nothing at load sets it.
 *
 * @param id 0 unless a patch file set it: the JSON's own id is never read ({@code EntityHandler.java:250-281})
 * @param sprites twelve sprite ids
 */
public record NpcDef(
        String name,
        String description,
        boolean aggressive,
        int attack,
        boolean attackable,
        boolean members,
        int bottomColour,
        int camera1,
        int camera2,
        String command1,
        String command2,
        int defense,
        int ranged,
        int hairColour,
        int hits,
        int respawnTime,
        int skinColour,
        List<Integer> sprites,
        int strength,
        int combatLevel,
        int topColour,
        int walkModel,
        int combatModel,
        int combatSprite,
        int roundMode,
        int id) {}
