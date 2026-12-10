package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.List;
import org.junit.jupiter.api.Test;

class PageBuildTest {

    @Test
    void theBuildIsTheEntryScriptsName() {
        String html = "<!doctype html><head><link rel=\"modulepreload\" href=\"/assets/three-Ab1.js\">"
                + "<script type=\"module\" crossorigin src=\"/assets/world-l_-h8WC1.js\"></script></head>";
        assertEquals("world-l_-h8WC1.js", PageBuild.of(html));
        assertEquals("world-x.js", PageBuild.of("<script type=\"module\" src=\"./assets/world-x.js\"></script>"));
        assertEquals("index-x.js", PageBuild.of("<script type=\"module\" src=\"/map/assets/index-x.js\"></script>"));
    }

    @Test
    void theServedBuildIsTheWorldPagesInTheJar() {
        String build = PageBuild.served();
        assertNotNull(build, PageBuild.PAGE);
        assertTrue(build.endsWith(".js"), build);
    }

    @Test
    void aNewBakeIsANewVersionThoughThePageIsTheSame() {
        String before = PageBuild.version("world-A.js", List.of("/c/realm-b/2222", "/c/realm-a/1111"));
        String after = PageBuild.version("world-A.js", List.of("/c/realm-b/2222", "/c/realm-a/3333"));
        assertEquals("world-A.js /c/realm-a/1111 /c/realm-b/2222", before);
        assertNotEquals(before, after);
        assertNull(PageBuild.version(null, List.of("/c/realm-a/1111")), "a dev page never reloads");
    }

    @Test
    void theBuildIsADigestOfThePagesVersionsAndWhenTheServiceStarted() {
        String build = PageBuild.of(java.util.Map.of("home", "home-A.js /c/a/1", "world", "world-A.js /c/a/1"), 1234).value();
        assertNotNull(build);
        assertTrue(build.matches("[0-9a-f]{16} 1234"), build);
        assertEquals(build.split(" ")[0], PageBuild.of(java.util.Map.of("home", "home-A.js /c/a/1", "world",
                "world-A.js /c/a/1"), 99).value().split(" ")[0], "a restart of the same build has its digest");
        assertNotEquals(build.split(" ")[0], PageBuild.of(java.util.Map.of("home", "home-A.js /c/a/1", "world",
                "world-A.js /c/a/2"), 1234).value().split(" ")[0], "a new bake is a new build");
        assertNull(PageBuild.of(java.util.Map.of(), 1234).value(), "a dev build has none");
    }

    @Test
    void aPageWithNoBundledEntryHasNoBuild() {
        assertNull(PageBuild.of("<script type=\"module\" src=\"/src/world/main.tsx\"></script>"));
    }
}
