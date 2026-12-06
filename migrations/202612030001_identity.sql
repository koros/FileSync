-- Operator-controlled local accounts. No public registration or implicit content rights.
CREATE TABLE identity_users (
    user_id UUID PRIMARY KEY,
    username TEXT COLLATE "C" NOT NULL UNIQUE CHECK (username ~ '^[a-z][a-z0-9_-]{0,63}$'),
    password_hash TEXT NOT NULL CHECK (char_length(password_hash) BETWEEN 80 AND 256 AND password_hash LIKE '$argon2id$v=19$%'),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE identity_bootstrap (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    operator_id UUID NOT NULL REFERENCES identity_users(user_id),
    completed_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE identity_sessions (
    token_verifier BYTEA PRIMARY KEY CHECK (octet_length(token_verifier) = 32),
    user_id UUID NOT NULL REFERENCES identity_users(user_id),
    issued_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMPTZ NOT NULL CHECK (expires_at > issued_at),
    revoked_at TIMESTAMPTZ
);
CREATE INDEX identity_sessions_expiry ON identity_sessions(expires_at);
CREATE TABLE identity_login_limits (
    bucket TEXT PRIMARY KEY CHECK (char_length(bucket) BETWEEN 3 AND 80),
    window_start TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    attempts INTEGER NOT NULL CHECK (attempts BETWEEN 1 AND 30)
);
