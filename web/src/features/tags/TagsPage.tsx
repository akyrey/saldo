import { Link } from "@tanstack/react-router";
import { ListFilter } from "lucide-react";
import { api, call } from "@/api/client";
import { Button } from "@/components/ui/button";
import { NamedItemsPage, type NamedItemsConfig } from "@/features/shared/NamedItemsPage";
import { mergeTags, tagsQuery, type Tag } from "./queries";

const config: NamedItemsConfig<Tag> = {
  title: "Tags",
  singular: "tag",
  query: tagsQuery,
  create: (name) => call(api.POST("/api/v1/tags", { body: { name } })),
  rename: (id, name) =>
    call(api.PATCH("/api/v1/tags/{id}", { params: { path: { id } }, body: { name } })),
  remove: (id) => call(api.DELETE("/api/v1/tags/{id}", { params: { path: { id } } })),
  confirmDelete: (tag) =>
    `Delete the tag ${tag.name}? It is removed from every transaction that has it.`,
  merge: (sourceId, intoId) => mergeTags([{ into: intoId, sources: [sourceId] }]),
  link: (tag) => (
    <Button size="icon" variant="ghost" asChild>
      <Link
        to="/transactions"
        search={{ tag_id: tag.id }}
        aria-label={`Transactions tagged ${tag.name}`}
        title="Show transactions"
      >
        <ListFilter />
      </Link>
    </Button>
  ),
  actions: (
    <Link to="/tags/duplicates" className="text-sm hover:underline">
      Find case duplicates
    </Link>
  ),
};

export function TagsPage() {
  return <NamedItemsPage config={config} />;
}
