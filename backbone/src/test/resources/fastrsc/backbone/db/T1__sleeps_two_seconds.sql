-- A migration slower than the tests' one-second socket timeout (MigrationTimeoutTest).
SELECT pg_sleep(2);
