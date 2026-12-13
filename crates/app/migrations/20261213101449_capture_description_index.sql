-- Quick capture finds an earlier payment by its description, ignoring
-- (ASCII) case, so typing "spesa amazon" copies what "Spesa Amazon" had.
CREATE INDEX splits_description ON splits (household_id, description COLLATE NOCASE);
