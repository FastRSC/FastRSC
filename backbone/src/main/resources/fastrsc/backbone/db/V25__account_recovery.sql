-- Account recovery (the world setting account_recovery, true unless set: docs/deploy.md), each table the account's, the
-- global name's, in every realm. With the setting false nothing reads or writes them (D-security-details-unkept,
-- D-no-recovery).

-- upstream's player_recovery (pending false) and player_change_recovery (pending true): five questions and their
-- answers hashed as passwords, and the two passwords before the current one, kept with the questions only. The password
-- is the account's user's: a change of it shifts them on every account of the user's that has questions.
CREATE TABLE account_recovery (
    account_id    bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    pending       boolean NOT NULL,
    questions     text[]  NOT NULL CHECK (cardinality(questions) = 5),
    answers       text[]  NOT NULL CHECK (cardinality(answers) = 5),
    set_ws        bigint  NOT NULL,
    set_ip        text    NOT NULL,
    previous_pass text    NOT NULL DEFAULT '',
    earlier_pass  text    NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, pending)
);

-- upstream's recovery_attempts, an attempt that reached its answers' check. Its players.lastRecoveryTryId, which
-- nothing reads, is the account's newest row here.
CREATE TABLE account_recovery_attempts (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id bigint NOT NULL REFERENCES accounts ON DELETE CASCADE,
    username   text   NOT NULL,
    at_ws      bigint NOT NULL,
    ip         text   NOT NULL
);
CREATE INDEX account_recovery_attempts_account ON account_recovery_attempts (account_id, id);

-- upstream's player_contact_details.
CREATE TABLE account_contact_details (
    account_id  bigint PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    full_name   text   NOT NULL,
    zip_code    text   NOT NULL,
    country     text   NOT NULL,
    email       text,
    modified_ws bigint NOT NULL,
    ip          text   NOT NULL
);

-- upstream's player_security_changes: a password change or recovery, recovery questions set or a change of them
-- submitted or cancelled, and contact details set, with the world that wrote it, upstream's eventAlias as event and a
-- message that holds no password, hash or answer (U113).
CREATE TABLE account_security_changes (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    world      integer NOT NULL,
    event      text    NOT NULL CHECK (event IN ('pass_change', 'recovery_change', 'contact_change')),
    at_ws      bigint  NOT NULL,
    ip         text    NOT NULL,
    message    text    NOT NULL
);
CREATE INDEX account_security_changes_account ON account_security_changes (account_id, id);
