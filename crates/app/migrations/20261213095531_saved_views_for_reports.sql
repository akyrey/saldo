-- Saved views for the report page too. SQLite cannot change a CHECK
-- constraint in place, so the table is rebuilt with the same columns and
-- rows. Nothing references saved_views, so dropping the old table is safe.
CREATE TABLE saved_views_new (
    id            TEXT PRIMARY KEY,
    household_id  TEXT NOT NULL REFERENCES households (id) ON DELETE CASCADE,
    name          TEXT NOT NULL,
    page          TEXT NOT NULL CHECK (page IN ('transactions', 'reports')),
    filters       TEXT NOT NULL CHECK (json_valid(filters)),
    sort_order    INTEGER NOT NULL DEFAULT 0,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    UNIQUE (household_id, page, name)
) STRICT;

INSERT INTO saved_views_new (id, household_id, name, page, filters, sort_order, created_at, updated_at)
SELECT id, household_id, name, page, filters, sort_order, created_at, updated_at FROM saved_views;

DROP TABLE saved_views;
ALTER TABLE saved_views_new RENAME TO saved_views;
