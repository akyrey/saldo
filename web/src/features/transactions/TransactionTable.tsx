import { ChevronDown, ChevronRight } from "lucide-react";
import { Fragment, useState } from "react";
import { Amount } from "@/components/Amount";
import { DateTile } from "@/components/DateTile";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { Account } from "@/features/accounts/queries";
import type { Category } from "@/features/categories/queries";
import { dayName, todayIso } from "@/lib/dates";
import { cn } from "@/lib/utils";
import { groupByDay, type CurrencyTotal, type DayGroup } from "./day-groups";
import type { TransactionGroup } from "./queries";
import { FUTURE_ROW, GroupRows, Totals, type RowContext, type Selection } from "./TransactionRows";

interface TransactionTableProps {
  groups: readonly TransactionGroup[];
  accounts: ReadonlyMap<string, Account>;
  categories: ReadonlyMap<string, Category>;
  /** On an account's page, money leaving that account shows as negative. */
  perspectiveAccountId?: string;
  /** Today as `YYYY-MM-DD`; later days go in the "Upcoming" section. Defaults to the clock. */
  today?: string;
  /** Select mode for bulk edits. */
  selection?: Selection;
}

/** The day's net total per currency: grey and beside the date, unlike a transaction's amount. */
function DayTotal({ totals }: { totals: readonly CurrencyTotal[] }) {
  if (totals.length === 0) return null;
  return (
    <span className="block text-xs text-muted-foreground">
      Total{" "}
      {totals.map((t, index) => (
        <Fragment key={t.currency}>
          {index > 0 ? " · " : null}
          <Amount value={t.amount} currency={t.currency} signed className="text-muted-foreground" />
        </Fragment>
      ))}
    </span>
  );
}

/** One day: a strong line above its heading, and faint lines between its transactions. */
function DaySection({ day, future, ctx }: { day: DayGroup; future: boolean; ctx: RowContext }) {
  return (
    <TableBody className="[&>tr:last-child>td]:pb-4">
      <TableRow
        data-testid="day-heading"
        className={cn(
          "border-t border-b-0 border-t-foreground/30 hover:bg-transparent",
          future && FUTURE_ROW,
        )}
      >
        {/* Two columns: the whole width on phones, where the others are hidden. */}
        <TableCell colSpan={2} className="pt-3.5 pb-1.5">
          <span className="flex items-center gap-3">
            <DateTile date={day.date} today={ctx.today} className="shrink-0" />
            <span>
              <span className="font-medium">{dayName(day.date, ctx.today)}</span>
              <DayTotal totals={day.totals} />
            </span>
          </span>
        </TableCell>
        {/* Safari and the macOS app draw the row's line only over cells that exist. */}
        <TableCell className="hidden md:table-cell" />
        <TableCell className="hidden sm:table-cell" />
        <TableCell className="hidden sm:table-cell" />
        <TableCell className="hidden sm:table-cell" />
      </TableRow>
      {day.groups.map((group) => (
        <GroupRows key={group.id} group={group} date={day.date} future={future} ctx={ctx} />
      ))}
    </TableBody>
  );
}

function UpcomingToggle(props: {
  open: boolean;
  count: number;
  totals: readonly CurrencyTotal[];
  onToggle: () => void;
}) {
  const Chevron = props.open ? ChevronDown : ChevronRight;
  return (
    <TableRow className="text-muted-foreground hover:bg-transparent">
      <TableCell className="whitespace-nowrap">
        <button
          type="button"
          aria-expanded={props.open}
          onClick={props.onToggle}
          className="inline-flex items-center gap-2 rounded text-sm font-medium text-muted-foreground hover:text-foreground"
        >
          <Chevron className="size-4" aria-hidden />
          Upcoming
          <span className="rounded-full bg-muted px-2 py-0.5 text-xs">{props.count}</span>
        </button>
      </TableCell>
      {/* Empty cells hide with their columns, so the total lines up at every width. */}
      <TableCell className="hidden sm:table-cell" />
      <TableCell className="hidden md:table-cell" />
      <TableCell className="hidden sm:table-cell" />
      <TableCell className="text-right">
        <Totals totals={props.totals} />
      </TableCell>
      <TableCell className="hidden sm:table-cell" />
    </TableRow>
  );
}

/** Transactions by day, newest first; days after today fold into an "Upcoming" section. */
export function TransactionTable(props: TransactionTableProps) {
  // null until the person toggles it: closed, unless the page has nothing else to show.
  const [upcomingToggled, setUpcomingToggled] = useState<boolean | null>(null);
  if (props.groups.length === 0) {
    return <p className="py-6 text-sm text-muted-foreground">No transactions match.</p>;
  }
  const ctx: RowContext = { ...props, today: props.today ?? todayIso() };
  const days = groupByDay(props.groups, ctx.today, props.perspectiveAccountId);
  const upcomingCount = days.upcoming.reduce((n, day) => n + day.groups.length, 0);
  const upcomingOpen = upcomingToggled ?? days.past.length === 0;
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead className="pl-4">Description</TableHead>
          <TableHead className="hidden sm:table-cell">From → To</TableHead>
          <TableHead className="hidden md:table-cell">Category</TableHead>
          <TableHead className="hidden sm:table-cell">Kind</TableHead>
          <TableHead className="text-right">Amount</TableHead>
          <TableHead className="hidden sm:table-cell">
            <span className="sr-only">Edit</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      {upcomingCount > 0 ? (
        <TableBody>
          <UpcomingToggle
            open={upcomingOpen}
            count={upcomingCount}
            totals={days.upcomingTotals}
            onToggle={() => setUpcomingToggled(!upcomingOpen)}
          />
        </TableBody>
      ) : null}
      {upcomingOpen
        ? days.upcoming.map((day) => <DaySection key={day.date} day={day} future ctx={ctx} />)
        : null}
      {days.past.map((day) => (
        <DaySection key={day.date} day={day} future={false} ctx={ctx} />
      ))}
    </Table>
  );
}
