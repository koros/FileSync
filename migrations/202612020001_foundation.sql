-- Foundation marker only; no identity, resource or policy schema exists yet.
CREATE TABLE filesync_schema (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    protocol_version INTEGER NOT NULL CHECK (protocol_version = 1)
);
INSERT INTO filesync_schema (singleton, protocol_version) VALUES (TRUE, 1);
