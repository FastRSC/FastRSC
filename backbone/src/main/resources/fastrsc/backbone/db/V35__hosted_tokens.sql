-- A hosted bot's token (docs/hosted-engine.md): one character's, on one realm, that only a seat on the hosted engine's
-- link opens; no bot link's HELLO and no client's password takes it, and a seat takes no other kind.
ALTER TABLE session_tokens DROP CONSTRAINT session_tokens_kind_check;
ALTER TABLE session_tokens ADD CONSTRAINT session_tokens_kind_check CHECK (kind IN ('browser', 'launcher', 'runner', 'hosted'));
