-- The transaction list shows groups newest first by their latest split date.
-- Computing that date per group made every page read the whole ledger, so
-- the group stores it and an index walks groups in list order: the first
-- page reads about one page's worth of rows.
--
-- Triggers keep it right on every write to splits (the transaction service,
-- imports, restores), so no code path can forget it. It is derived data,
-- like an index, so changing it appends no event.
ALTER TABLE transaction_groups ADD COLUMN sort_date TEXT;

UPDATE transaction_groups SET sort_date = (
    SELECT max(s.date) FROM splits s
    WHERE s.household_id = transaction_groups.household_id AND s.group_id = transaction_groups.id
);

CREATE INDEX transaction_groups_sort ON transaction_groups (household_id, sort_date, id);

CREATE TRIGGER splits_sort_date_insert AFTER INSERT ON splits
BEGIN
    UPDATE transaction_groups SET sort_date = (
        SELECT max(date) FROM splits WHERE household_id = NEW.household_id AND group_id = NEW.group_id
    ) WHERE household_id = NEW.household_id AND id = NEW.group_id;
END;

-- An upsert that hits an existing split fires this, not the insert trigger.
CREATE TRIGGER splits_sort_date_update AFTER UPDATE OF date, group_id ON splits
BEGIN
    UPDATE transaction_groups SET sort_date = (
        SELECT max(date) FROM splits WHERE household_id = NEW.household_id AND group_id = NEW.group_id
    ) WHERE household_id = NEW.household_id AND id = NEW.group_id;
    UPDATE transaction_groups SET sort_date = (
        SELECT max(date) FROM splits WHERE household_id = OLD.household_id AND group_id = OLD.group_id
    ) WHERE household_id = OLD.household_id AND id = OLD.group_id AND OLD.group_id <> NEW.group_id;
END;

CREATE TRIGGER splits_sort_date_delete AFTER DELETE ON splits
BEGIN
    UPDATE transaction_groups SET sort_date = (
        SELECT max(date) FROM splits WHERE household_id = OLD.household_id AND group_id = OLD.group_id
    ) WHERE household_id = OLD.household_id AND id = OLD.group_id;
END;
