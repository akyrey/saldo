import { useState } from "react";
import { DatePicker } from "@/components/DatePicker";
import { Field } from "@/components/Field";
import { Spinner } from "@/components/Spinner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { SOURCE_KINDS, type SourceSearch } from "./sources-model";

interface SourceRowFiltersProps {
  value: SourceSearch;
  isSearching: boolean;
  /** Called with the changed filters; the page resets to 1. */
  onChange: (changes: Partial<SourceSearch>) => void;
}

/** Search and filters for the stored rows; they live in the URL. */
export function SourceRowFilters({ value, isSearching, onChange }: SourceRowFiltersProps) {
  const [text, setText] = useState(value.q ?? "");
  return (
    <div className="flex flex-col gap-3 rounded-lg border p-3">
      <form
        className="flex items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          onChange({ q: text.trim() || undefined });
        }}
      >
        <Field id="rows-q" label="Search" className="flex-1">
          <Input
            id="rows-q"
            type="search"
            placeholder="Item, shop, order or transaction code"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </Field>
        <Button type="submit" variant="secondary" aria-busy={isSearching}>
          {isSearching ? <Spinner label="Searching" /> : null}
          Search
        </Button>
      </form>
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Field id="rows-kind" label="Source">
          <NativeSelect
            id="rows-kind"
            value={value.kind ?? ""}
            onChange={(e) => onChange({ kind: e.target.value || undefined })}
          >
            <option value="">Any source</option>
            {Object.entries(SOURCE_KINDS).map(([kind, label]) => (
              <option key={kind} value={kind}>
                {label}
              </option>
            ))}
          </NativeSelect>
        </Field>
        <Field id="rows-used" label="Used">
          <NativeSelect
            id="rows-used"
            value={value.used === undefined ? "" : String(value.used)}
            onChange={(e) =>
              onChange({ used: e.target.value === "" ? undefined : e.target.value === "true" })
            }
          >
            <option value="">Any</option>
            <option value="true">Used</option>
            <option value="false">Not used yet</option>
          </NativeSelect>
        </Field>
        <Field id="rows-from" label="From">
          <DatePicker
            id="rows-from"
            value={value.from ?? ""}
            onChange={(from) => onChange({ from: from || undefined })}
          />
        </Field>
        <Field id="rows-to" label="To">
          <DatePicker
            id="rows-to"
            value={value.to ?? ""}
            onChange={(to) => onChange({ to: to || undefined })}
          />
        </Field>
      </div>
    </div>
  );
}
