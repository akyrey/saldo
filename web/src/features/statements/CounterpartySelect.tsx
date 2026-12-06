import type { Account } from "@/features/accounts/queries";
import { AccountSelect } from "@/features/transactions/AccountSelect";
import type { Line, LinePatch } from "./queries";
import { isMoneyOut } from "./reference-model";
import { newCounterpartyName, proposalOf } from "./review-model";

const COUNTERPARTY_TYPES = ["asset", "liability", "expense", "revenue"];

interface CounterpartySelectProps {
  line: Line;
  currency: string;
  /** The statement's account, which cannot be its own counterparty. */
  accountId: string;
  accounts: readonly Account[];
  onChange: (position: number, patch: LinePatch) => void;
}

/** The counterparty commit looks up or creates: the proposal's, when kept. */
function newName(line: Line): string {
  const proposal = proposalOf(line.proposal);
  return proposal && line.use_proposal ? proposal.counterparty : newCounterpartyName(line);
}

/** Who a created line is with; left empty, commit makes an account named after the line. */
export function CounterpartySelect(props: CounterpartySelectProps) {
  const { line, currency, accountId, accounts, onChange } = props;
  const chosen = line.counterparty_account_id ?? "";
  const label = `Counterparty for ${line.booked_date} ${line.description}`;
  return (
    <AccountSelect
      aria-label={label}
      accounts={accounts.filter((a) => a.id !== accountId)}
      types={COUNTERPARTY_TYPES}
      value={chosen}
      // Also shows while a chosen account is not in the list (still loading).
      placeholder={chosen ? "Chosen account" : `New account: ${newName(line)}`}
      clearable
      create={{ type: isMoneyOut(line) ? "expense" : "revenue", currency }}
      onChange={(id) => onChange(line.position, { counterparty_account_id: id || null })}
    />
  );
}
