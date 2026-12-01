-- Meal voucher plans (owner's request, 2026-12-01). A voucher account (an
-- asset account) pays as much of a new withdrawal as its vouchers can cover;
-- the server books the rest from remainder_account_id in the same group.
-- face_values are minor units in the remainder account's currency, e.g.
-- [800, 1000] for 8.00 and 10.00 vouchers.
CREATE TABLE voucher_plans (
    account_id            TEXT PRIMARY KEY,
    household_id          TEXT NOT NULL REFERENCES households (id) ON DELETE CASCADE,
    remainder_account_id  TEXT NOT NULL,
    face_values           TEXT NOT NULL CHECK (json_valid(face_values)),
    max_per_payment       INTEGER CHECK (max_per_payment > 0),
    created_at            TEXT NOT NULL,
    updated_at            TEXT NOT NULL,
    UNIQUE (household_id, account_id),
    FOREIGN KEY (household_id, account_id) REFERENCES accounts (household_id, id) ON DELETE CASCADE,
    FOREIGN KEY (household_id, remainder_account_id) REFERENCES accounts (household_id, id),
    CHECK (account_id <> remainder_account_id)
) STRICT;
CREATE INDEX voucher_plans_remainder ON voucher_plans (remainder_account_id);
