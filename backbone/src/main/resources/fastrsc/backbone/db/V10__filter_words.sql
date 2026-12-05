-- The chat filter's lists, the deployment's where upstream's are one world's badwords.txt, goodwords.txt and
-- alertwords.txt (MessageFilter.java:27-126, :406-431; WordLists, D-filter-words-shared). A row a line of a file: a
-- list's order is its rows' position, a word put on goes last, and a world reads the rows in that order as upstream
-- reads a file's lines. A word may be on a list twice, as a file's line may.
CREATE TABLE filter_words (
    kind     text   NOT NULL CHECK (kind IN ('bad', 'good', 'alert')),
    position bigint GENERATED ALWAYS AS IDENTITY,
    word     text   NOT NULL,
    PRIMARY KEY (kind, position)
);
CREATE INDEX filter_words_word ON filter_words (kind, word);

-- Each word a data root's file has given the store, so it is taken once.
CREATE TABLE filter_word_imports (
    kind        text        NOT NULL CHECK (kind IN ('bad', 'good', 'alert')),
    word        text        NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (kind, word)
);

-- Each list's version: every change of the list locks its row and bumps it, so the list's changes are ordered by their
-- commits, and every world applies them in that order (WordLists).
CREATE TABLE filter_word_versions (
    kind    text   PRIMARY KEY CHECK (kind IN ('bad', 'good', 'alert')),
    version bigint NOT NULL
);
INSERT INTO filter_word_versions (kind, version) VALUES ('bad', 0), ('good', 0), ('alert', 0);
