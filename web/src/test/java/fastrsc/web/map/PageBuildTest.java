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
    void aPageWithNoBundledEntryHasNoBuild() {
        assertNull(PageBuild.of("<script type=\"module\" src=\"/src/world/main.tsx\"></script>"));
    }
}
