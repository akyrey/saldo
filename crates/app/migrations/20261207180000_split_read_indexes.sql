-- Indexes for the slowest reads, so they touch far fewer database pages.

-- The splits of a group, and each group's date for sorting the transaction
-- list. Also serves the foreign key to transaction_groups.
CREATE INDEX splits_household_group ON splits (household_id, group_id, date);

-- Balances and net worth, summed from the index without reading the table.
CREATE INDEX splits_balance ON splits (household_id, date, source_account_id, destination_account_id,
                                       amount_minor, foreign_currency_code, foreign_amount_minor);

-- What was spent on a budget between two dates, also from the index alone.
CREATE INDEX splits_budget_spend ON splits (household_id, budget_id, date, kind, amount_minor, currency_code,
                                            foreign_amount_minor, foreign_currency_code)
    WHERE budget_id IS NOT NULL;
