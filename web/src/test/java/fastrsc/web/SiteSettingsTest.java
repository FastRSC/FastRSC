package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The {@code site.} settings: none means no provider and the password login on; Discord's endpoints and the identify
 * scope known; the secret from a file or the environment, never the properties, and never printed; the redirect URI
 * from the public URL; and what cannot be used refused by its key.
 */
class SiteSettingsTest {

    @TempDir
    Path dir;

    private static Properties of(String... kv) {
        Properties p = new Properties();
        for (int i = 0; i < kv.length; i += 2) {
            p.setProperty(kv[i], kv[i + 1]);
        }
        return p;
    }

    private SiteSettings read(Properties p) {
        return SiteSettings.of(p, dir, Map.of("DISCORD_SECRET", "from-env")::get);
    }

    @Test
    void none_is_no_provider() {
        SiteSettings s = read(of());
        assertTrue(s.providers().isEmpty());
        assertTrue(s.realmLabels().isEmpty());
    }

    @Test
    void invite_codes_are_a_list_and_never_shown() {
        assertFalse(read(of()).invites().required(), "none: sign-up is open");
        assertFalse(read(of("site.invite_codes", " , ")).invites().required(), "empty: sign-up is open");
        SiteSettings.Invites i = read(of("site.invite_codes", " alpha-1, beta2 ,")).invites();
        assertTrue(i.required());
        assertEquals(java.util.List.of("alpha-1", "beta2"), i.codes());
        assertTrue(i.admit("alpha-1"));
        assertTrue(i.admit(" beta2 "));
        assertFalse(i.admit("Alpha-1"), "a code's case is its own");
        assertFalse(i.admit("gamma"));
        assertFalse(i.admit(""));
        assertFalse(i.admit(null));
        assertFalse(i.toString().contains("alpha") || read(of("site.invite_codes", "alpha-1")).toString().contains("alpha"));
        assertThrows(IllegalArgumentException.class, () -> read(of("site.invite_codes", "two words")));
        assertThrows(IllegalArgumentException.class, () -> read(of("site.invite_codes", "x".repeat(SiteSettings.MAX_INVITE + 1))));
    }

    @Test
    void a_realms_label_is_its_own_key() {
        SiteSettings s = read(of("site.realm.radium.label", " Authentic ", "site.realm.kimchi.label", "Custom content",
                "site.realm.blank.label", " "));
        assertEquals(Map.of("radium", new SiteSettings.RealmLabel("Authentic", null), "kimchi",
                new SiteSettings.RealmLabel("Custom content", null)), s.realmLabels());
        assertThrows(IllegalArgumentException.class, () -> read(of("site.realm.a.b.label", "x")));
    }

    @Test
    void a_realms_label_links_to_a_site_path_or_an_https_url() {
        SiteSettings s = read(of("site.realm.kimchi.label", "Custom content", "site.realm.kimchi.label_href",
                " /faq#what-custom-content-does-kimchi-have ", "site.realm.radium.label", "Authentic",
                "site.realm.radium.label_href", "https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw"));
        assertEquals(new SiteSettings.RealmLabel("Custom content", "/faq#what-custom-content-does-kimchi-have"),
                s.realmLabels().get("kimchi"));
        assertEquals("https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw", s.realmLabels().get("radium").href());
        for (String bad : List.of("faq", "//evil.example/x", "/\\evil.example", "/a b", "http://example.com/",
                "javascript:alert(1)", "https:///nohost")) {
            assertThrows(IllegalArgumentException.class, () -> read(of("site.realm.kimchi.label", "x",
                    "site.realm.kimchi.label_href", bad)), bad);
        }
        assertThrows(IllegalArgumentException.class, () -> read(of("site.realm.kimchi.label_href", "/faq")));
        assertThrows(IllegalArgumentException.class, () -> read(of("site.realm.a.b.label_href", "/faq")));
    }

    @Test
    void discord_is_known_and_its_secret_never_shown() throws Exception {
        Files.writeString(dir.resolve("secret"), "from-file\n");
        SiteSettings s = read(of("site.public_url", "https://fastrsc.example/", "site.oauth.providers", "discord",
                "site.oauth.discord.client_id", "123", "site.oauth.discord.client_secret_file", "secret"));
        SiteSettings.Provider p = s.providers().getFirst();
        assertEquals("from-file", p.clientSecret());
        assertEquals("identify", p.scope());
        assertEquals(URI.create("https://discord.com/oauth2/authorize"), p.authorizeUrl());
        assertEquals(URI.create("https://discord.com/api/oauth2/token"), p.tokenUrl());
        assertEquals(URI.create("https://discord.com/api/users/@me"), p.userUrl());
        assertEquals("id global_name", p.subjectField() + " " + p.displayField());
        assertTrue(p.pkce());
        assertEquals(URI.create("https://fastrsc.example/api/auth/oauth/discord/callback"), s.redirectUri(p));
        assertFalse(p.toString().contains("from-file"));
        SiteSettings env = read(of("site.public_url", "https://fastrsc.example", "site.oauth.providers", "discord",
                "site.oauth.discord.client_id", "123", "site.oauth.discord.client_secret_env", "DISCORD_SECRET"));
        assertEquals("from-env", env.providers().getFirst().clientSecret());
    }

    @Test
    void what_cannot_be_used_is_refused_by_its_key() {
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> read(of("site.oauth.providers", "discord",
                "site.oauth.discord.client_id", "123", "site.oauth.discord.client_secret_env", "DISCORD_SECRET")));
        assertTrue(e.getMessage().startsWith("site.public_url"), e.getMessage());
        e = assertThrows(IllegalArgumentException.class, () -> read(of("site.public_url", "https://x.example", "site.oauth.providers",
                "discord", "site.oauth.discord.client_id", "123")));
        assertTrue(e.getMessage().contains("client_secret"), e.getMessage());
        e = assertThrows(IllegalArgumentException.class, () -> read(of("site.public_url", "https://x.example", "site.oauth.providers",
                "discord", "site.oauth.discord.client_id", "123", "site.oauth.discord.client_secret_env", "UNSET")));
        assertTrue(e.getMessage().contains("empty"), e.getMessage());
        e = assertThrows(IllegalArgumentException.class, () -> read(of("site.public_url", "https://x.example", "site.oauth.providers",
                "gitlab", "site.oauth.gitlab.client_id", "1", "site.oauth.gitlab.client_secret_env", "DISCORD_SECRET")));
        assertTrue(e.getMessage().contains("authorize_url"), "another provider names its endpoints: " + e.getMessage());
        assertThrows(IllegalArgumentException.class, () -> read(of("site.public_url", "javascript:alert(1)")));
    }
}
