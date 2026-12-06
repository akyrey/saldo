import { Link } from "@tanstack/react-router";
import { ListFilter } from "lucide-react";
import { api, call } from "@/api/client";
import { Button } from "@/components/ui/button";
import { NamedItemsPage, type NamedItemsConfig } from "@/features/shared/NamedItemsPage";
import { CategoryColorPicker } from "./CategoryColorPicker";
import { categoriesQuery, mergeCategories, type Category } from "./queries";

const config: NamedItemsConfig<Category> = {
  title: "Categories",
  singular: "category",
  query: categoriesQuery,
  create: (name) => call(api.POST("/api/v1/categories", { body: { name } })),
  rename: (id, name) =>
    call(api.PATCH("/api/v1/categories/{id}", { params: { path: { id } }, body: { name } })),
  remove: (id) => call(api.DELETE("/api/v1/categories/{id}", { params: { path: { id } } })),
  confirmDelete: (category) =>
    `Delete the category ${category.name}? Its transactions are left without a category.`,
  link: (category) => (
    <Button size="icon" variant="ghost" asChild>
      <Link
        to="/transactions"
        search={{ category_id: category.id }}
        aria-label={`Transactions in ${category.name}`}
        title="Show transactions"
      >
        <ListFilter />
      </Link>
    </Button>
  ),
  decorate: (category) => <CategoryColorPicker category={category} />,
  merge: (sourceId, intoId) => mergeCategories(intoId, [sourceId]),
};

export function CategoriesPage() {
  return <NamedItemsPage config={config} />;
}
