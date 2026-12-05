package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * What {@link Database#open} refuses to run on: a schema a newer jar migrated, and one where a migration that ran has
 * another text than the jar's. A schema recorded before migrations carried checksums takes them at its next open.
 */
class SchemaGuardTest {

    @Test
    void a_schema_holding_a_migration_the_jar_does_not_have_is_refused() {
        String url = Pg.fresh();
        Pg.open(url, "first").close();
        Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('V999__later', 'abc')");
        Pg.exec(url, "UPDATE schema_migrations SET checksum = NULL WHERE name = 'V1__schema'");

        Database.SchemaMismatch refused = assertThrows(Database.SchemaMismatch.class, () -> Pg.open(url, "older"));

        assertTrue(refused.getMessage().contains("V999__later"), refused.getMessage());
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM schema_migrations WHERE checksum IS NULL"), "nothing was written");
        Pg.exec(url, "DELETE FROM schema_migrations WHERE name = 'V999__later'");
        Pg.open(url, "again").close();
    }

    @Test
    void an_applied_migration_with_another_text_is_refused() {
        String url = Pg.fresh();
        Pg.open(url, "first").close();
        Pg.exec(url, "UPDATE schema_migrations SET checksum = 'abc' WHERE name = 'V1__schema'");

        Database.SchemaMismatch refused = assertThrows(Database.SchemaMismatch.class, () -> Pg.open(url, "edited"));

        assertTrue(refused.getMessage().contains("V1__schema"), refused.getMessage());
    }

    @Test
    void a_schema_from_before_checksums_takes_the_jars_and_is_then_checked() {
        String url = Pg.fresh();
        Pg.open(url, "first").close();
        long migrations = Pg.one(url, "SELECT count(*) FROM schema_migrations");
        Pg.exec(url, "ALTER TABLE schema_migrations DROP COLUMN checksum");

        Pg.open(url, "upgraded").close();

        assertEquals(migrations, Pg.one(url, "SELECT count(*) FROM schema_migrations WHERE length(checksum) = 64"));
        assertEquals(migrations, Pg.one(url, "SELECT count(*) FROM schema_migrations"));
        Pg.open(url, "again").close();
    }
}
