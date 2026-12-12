CREATE TABLE clicks (
    id INTEGER PRIMARY KEY,
    link_id TEXT NOT NULL,
    clicked_at INTEGER NOT NULL, -- Unix seconds, UTC
    referrer_host TEXT,
    utm_source TEXT,
    utm_medium TEXT,
    utm_campaign TEXT,
    utm_term TEXT,
    utm_content TEXT,
    visitor BLOB NOT NULL -- SHA-256 over a daily salt, the IP and the user agent
) STRICT;

CREATE INDEX clicks_clicked_at ON clicks (clicked_at);
