import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { X } from "lucide-react";
import { NativeSelect } from "@/components/ui/native-select";
import { membersQuery } from "@/features/auth/queries";
import { parseScope } from "@/features/shared/scope";

/** Sets `?scope=` on the current page; the household is no parameter at all. */
function useSetScope(): (value: string) => void {
  const navigate = useNavigate();
  return (value) => {
    const next = parseScope(value);
    void navigate({
      to: ".",
      search: (prev) => ({ ...prev, scope: next === "household" ? undefined : next }),
    });
  };
}

/**
 * Mine / a member / the whole household. The choice lives in `?scope=`. It
 * sits in the "More" menu, as it is changed rarely; [`ScopeChip`] shows a
 * choice other than the household in the header.
 */
export function ScopeSwitch({ currentUserId }: { currentUserId: string }) {
  const { scope } = useSearch({ from: "/app" });
  const setScope = useSetScope();
  const members = useQuery(membersQuery);
  const others = (members.data ?? []).filter((m) => m.user_id !== currentUserId);

  return (
    <NativeSelect
      aria-label="Scope"
      className="h-8 w-full"
      value={scope ?? "household"}
      onChange={(event) => setScope(event.target.value)}
    >
      <option value="household">Household</option>
      <option value="mine">Mine</option>
      {others.map((member) => (
        <option key={member.user_id} value={`user:${member.user_id}`}>
          {member.display_name}
        </option>
      ))}
    </NativeSelect>
  );
}

/** In the header while the scope is not the household: what is shown, and a way back. */
export function ScopeChip({ currentUserId }: { currentUserId: string }) {
  const { scope } = useSearch({ from: "/app" });
  const setScope = useSetScope();
  const members = useQuery(membersQuery);
  if (!scope || scope === "household") return null;
  const memberId = scope.startsWith("user:") ? scope.slice("user:".length) : currentUserId;
  const name =
    scope === "mine"
      ? "Mine"
      : (members.data?.find((m) => m.user_id === memberId)?.display_name ?? "Member");
  return (
    <button
      type="button"
      onClick={() => setScope("household")}
      title="Show the whole household"
      aria-label={`Showing ${name}; show the whole household`}
      className="flex h-7 items-center gap-1 rounded-full bg-accent px-2.5 text-xs font-medium"
    >
      {name}
      <X className="size-3" aria-hidden />
    </button>
  );
}
