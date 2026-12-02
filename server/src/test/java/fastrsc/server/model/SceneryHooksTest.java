package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.spawn.SceneryLoc;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * A region's scenery and boundaries change only through {@link SceneryChanges}: its boot, {@code register} and
 * {@code unregister}, which journal each change for the world feed. {@link Regions} adds and removes an object only for
 * the {@link SceneryChanges.Hook} only SceneryChanges holds, hands its lists out read only ({@link RegionObjects}), and an object's place, id
 * and removal cannot be changed once made; every project's main sources name the hook nowhere else.
 */
class SceneryHooksTest {

    /** The files that may name the hook: its holder and the classes that take it. */
    private static final Set<String> HOLDERS =
            Set.of("SceneryChanges.java", "Regions.java", "WorldObject.java", "RegionObjects.java");

    /**
     * The hook, what an object's removal is marked with, a region's own list, an object made, and the fields that hold
     * them reached by reflection: each only in {@link #HOLDERS}.
     */
    private static final Pattern HOOKED = Pattern.compile("\\bSceneryChanges\\s*\\.\\s*(Hook|HOOK)\\b|\\.unregistered\\s*\\("
            + "|\\.changeable\\s*\\(|\\bnew\\s+(WorldObject|RegionObjects)\\s*\\("
            + "|\\bget(Declared)?Fields?\\s*\\(\\s*\"(HOOK|removed|objects|list|booted|journal)\"|privateLookupIn\\s*\\(\\s*(Regions|"
            + "RegionObjects|SceneryChanges|WorldObject)\\b");

    /**
     * Every method {@link Regions} declares: one added must be read for whether it changes a region's objects, which only
     * {@code add} and {@code remove} do, for the hook, before it is named here.
     */
    private static final Set<String> REGIONS_METHODS = Set.of(
            "add[GroundItem]",
            "add[WorldObject, Hook]",
            "firstNpc[int]",
            "firstOnTile[int, int]",
            "firstPlayer[int]",
            "itemCell[int, int]",
            "itemCells[int]",
            "itemTimes[int]",
            "itemRemovals[]",
            "itemsPlaced[int]",
            "items[int]",
            "moved[Npc]",
            "moved[Player]",
            "next[Npc]",
            "npcAt[int, int, Predicate]",
            "npcAt[int, int]",
            "npcMayStand[int, int]",
            "objectRemovals[]",
            "objectsAdded[int]",
            "objectsRemoved[int]",
            "objects[int]",
            "playerAt[int, int, Predicate]",
            "playerAt[int, int]",
            "playerMayStand[int, int]",
            "players[int]",
            "regionAt[int, int]",
            "regionOf[int, int]",
            "remove[GroundItem]",
            "remove[Npc]",
            "remove[Player]",
            "remove[WorldObject, Hook]",
            "removedItem[long]",
            "removedItemCell[long]",
            "removedItemId[long]",
            "removedObject[long]");

    @Test
    void aRegionsObjectsCannotBeChangedByWhatReadsThem() {
        Regions regions = new Regions();
        WorldObject o = new WorldObject(new SceneryLoc(1, 120, 650, 0, 0));
        regions.add(o, hook());
        RegionObjects in = regions.objects(Regions.regionOf(120, 650));
        assertEquals(List.of(o), in.toList());
        assertThrows(UnsupportedOperationException.class, () -> {
            var it = in.iterator();
            it.next();
            it.remove();
        });
        Set<String> open = new TreeSet<>();
        for (Method m : RegionObjects.class.getDeclaredMethods()) {
            if (Modifier.isPublic(m.getModifiers())) {
                open.add(m.getName());
            }
        }
        assertEquals(Set.of("get", "isEmpty", "iterator", "size", "toList"), open, "RegionObjects only reads");
        assertTrue(regions.objects(0).isEmpty());
        regions.remove(o, hook());
        assertTrue(in.isEmpty(), "the view follows the region's list");
        assertThrows(NullPointerException.class, () -> regions.add(o, null), "no change without the hook");
        assertThrows(NullPointerException.class, () -> regions.remove(o, null));
    }

    @Test
    void onlyTheHookChangesARegionsObjects() throws ReflectiveOperationException {
        Set<String> declared = new TreeSet<>();
        for (Method m : Regions.class.getDeclaredMethods()) {
            if (!m.isSynthetic()) {
                declared.add(m.getName() + Arrays.stream(m.getParameterTypes()).map(Class::getSimpleName).toList());
            }
        }
        assertEquals(REGIONS_METHODS, declared, "Regions' methods");
        for (Method m : Regions.class.getDeclaredMethods()) {
            if (Arrays.asList(m.getParameterTypes()).contains(WorldObject.class)) {
                assertEquals(List.of(WorldObject.class, SceneryChanges.Hook.class), List.of(m.getParameterTypes()),
                        "Regions." + m.getName() + " takes an object only with the hook");
                assertFalse(Modifier.isPublic(m.getModifiers()), "Regions." + m.getName());
            }
        }
        assertTrue(Modifier.isPrivate(Regions.class.getDeclaredField("objects").getModifiers()), "Regions.objects is its own");
        assertTrue(Modifier.isPrivate(RegionObjects.class.getDeclaredField("list").getModifiers()));
        assertFalse(Modifier.isPublic(RegionObjects.class.getDeclaredMethod("changeable").getModifiers()));
        assertTrue(Modifier.isPrivate(SceneryChanges.class.getDeclaredField("booted").getModifiers()));
        var made = SceneryChanges.Hook.class.getDeclaredConstructors();
        assertEquals(1, made.length);
        assertTrue(Modifier.isPrivate(made[0].getModifiers()), "only SceneryChanges makes the hook");
        Field hook = SceneryChanges.class.getDeclaredField("HOOK");
        assertTrue(Modifier.isPrivate(hook.getModifiers()) && Modifier.isFinal(hook.getModifiers()));
        for (Method m : SceneryChanges.class.getDeclaredMethods()) {
            assertFalse(m.getReturnType() == SceneryChanges.Hook.class, "SceneryChanges." + m.getName() + " hands the hook out");
        }
        // An object made stands as it was made: its place, id, side and kind are its loc's, a record's, and its removal
        // is marked only with the hook. permId is what a client before 157 is shown, and content its own view.
        assertTrue(SceneryLoc.class.isRecord());
        Set<String> open = new TreeSet<>();
        for (Field f : WorldObject.class.getDeclaredFields()) {
            if (!Modifier.isPrivate(f.getModifiers()) && !Modifier.isFinal(f.getModifiers())) {
                open.add(f.getName());
            }
        }
        assertEquals(Set.of("content", "permId"), open, "WorldObject's fields that can be set");
        assertTrue(Modifier.isFinal(WorldObject.class.getDeclaredField("loc").getModifiers()));
        assertFalse(Modifier.isPublic(WorldObject.class.getDeclaredMethod("unregistered", SceneryChanges.Hook.class)
                .getModifiers()));
    }

    @Test
    void theScanFindsEachWayAround() {
        for (String line : List.of("regions.add(o, SceneryChanges.HOOK);", "SceneryChanges.Hook h = null;", "o.unregistered(h);",
                "world.regions.objects(r).changeable().clear();", "new WorldObject(loc)", "new RegionObjects(l)",
                "SceneryChanges.class.getDeclaredField(\"HOOK\")", "WorldObject.class.getDeclaredField(\"removed\")",
                "MethodHandles.privateLookupIn(Regions.class, lookup)")) {
            assertTrue(HOOKED.matcher(line).find(), line);
        }
    }

    @Test
    void noOtherSourceNamesTheHook() throws IOException {
        String roots = System.getProperty("fastrsc.mainSources");
        assertTrue(roots != null && !roots.isBlank(), "-Dfastrsc.mainSources, the build's");
        List<String> found = new ArrayList<>();
        int read = 0;
        boolean holders = false;
        for (String root : roots.split(File.pathSeparator)) {
            List<Path> files;
            try (Stream<Path> s = Files.walk(Path.of(root))) {
                files = s.filter(p -> p.toString().endsWith(".java")).sorted().toList();
            }
            for (Path f : files) {
                read++;
                boolean holder = HOLDERS.contains(f.getFileName().toString())
                        && f.getParent().endsWith(Path.of("fastrsc", "server", "model"));
                holders |= holder;
                List<String> lines = Files.readAllLines(f);
                for (int i = 0; i < lines.size(); i++) {
                    Matcher m = HOOKED.matcher(lines.get(i));
                    if (!holder && m.find()) {
                        found.add(f + ":" + (i + 1) + ": " + lines.get(i).strip());
                    }
                }
            }
        }
        assertTrue(read > 1000 && holders, "every module's sources read: " + read);
        assertEquals(List.of(), found, "a region's objects change only in SceneryChanges");
    }

    /** What only {@link SceneryChanges} holds, taken for a bare {@link Regions}. */
    static SceneryChanges.Hook hook() {
        try {
            Field f = SceneryChanges.class.getDeclaredField("HOOK");
            f.setAccessible(true);
            return (SceneryChanges.Hook) f.get(null);
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    @Test
    void theHookIsOne() {
        assertSame(hook(), hook());
    }
}
