-- A statement line can be created like an existing transaction: it keeps its
-- own date and amount, and takes the split's description, category, budget,
-- bill and tags. Deleting that split leaves the line without a reference.
ALTER TABLE statement_lines ADD COLUMN reference_split_id TEXT REFERENCES splits (id) ON DELETE SET NULL;
-- Deleting a split looks its references up.
CREATE INDEX statement_lines_reference ON statement_lines (reference_split_id);
