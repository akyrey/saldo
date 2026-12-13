import { describe, expect, it } from "vitest";
import {
  bookedSummary,
  captureForm,
  captureRequest,
  NO_CHOICES,
  SHARED_PHOTO,
  takeSharedPhoto,
  type CaptureProposal,
} from "./capture-model";

const PROPOSAL: CaptureProposal = {
  kind: "withdrawal",
  date: "2026-12-04",
  amount: "4.50",
  currency: "EUR",
  account: { id: "a1", name: "Satispay" },
  payee: { id: null, name: "caffè" },
  category: null,
  budget: null,
  tags: [],
  description: "caffè",
};

/** A Cache Storage with one cache, enough for `takeShared`. */
function fakeCaches(entries: Record<string, Response>): CacheStorage {
  const store = new Map(Object.entries(entries));
  const cache = {
    match: async (key: string) => store.get(key),
    delete: async (key: string) => store.delete(key),
  };
  return { open: async () => cache } as unknown as CacheStorage;
}

describe("capture model", () => {
  it("sends only the choices that were made", () => {
    expect(captureRequest(" 4.50 caffè ", NO_CHOICES)).toEqual({ text: "4.50 caffè" });
    expect(
      captureRequest("4.50 caffè", {
        ...NO_CHOICES,
        accountId: "a1",
        categoryId: "c1",
        budgetId: "b1",
        tagIds: ["t1"],
        description: " Bar ",
      }),
    ).toEqual({
      text: "4.50 caffè",
      account_id: "a1",
      category_id: "c1",
      budget_id: "b1",
      tag_ids: ["t1"],
      description: "Bar",
    });
  });

  it("sends an empty tag list when the proposed tags were removed", () => {
    expect(captureRequest("4 bar", { ...NO_CHOICES, tagIds: [] })).toEqual({
      text: "4 bar",
      tag_ids: [],
    });
  });

  it("builds the multipart form with the photo", () => {
    const photo = new File(["x"], "r.jpg", { type: "image/jpeg" });
    const form = captureForm({ text: "4 bar", account_id: "a1" }, photo);
    expect(form.get("text")).toBe("4 bar");
    expect(form.get("account_id")).toBe("a1");
    expect((form.get("photo") as File).name).toBe("r.jpg");
  });

  it("sends tags as one form part each, or one empty part for none", () => {
    const photo = new File(["x"], "r.jpg", { type: "image/jpeg" });
    expect(captureForm({ text: "4 bar", tag_ids: ["t1", "t2"] }, photo).getAll("tag_ids")).toEqual([
      "t1",
      "t2",
    ]);
    expect(captureForm({ text: "4 bar", tag_ids: [] }, photo).getAll("tag_ids")).toEqual([""]);
    expect(captureForm({ text: "4 bar" }, photo).has("tag_ids")).toBe(false);
  });

  it("summarises what was booked", () => {
    expect(bookedSummary(PROPOSAL)).toBe("4.50 EUR to caffè");
    expect(bookedSummary({ ...PROPOSAL, kind: "deposit" })).toBe("4.50 EUR from caffè");
  });

  it("takes a shared photo once", async () => {
    const storage = fakeCaches({
      [SHARED_PHOTO]: new Response(new Blob(["img"], { type: "image/png" }), {
        headers: {
          "content-type": "image/png",
          "x-filename": encodeURIComponent("scontrino 1.png"),
        },
      }),
    });
    const photo = await takeSharedPhoto(storage);
    expect(photo?.name).toBe("scontrino 1.png");
    expect(photo?.type).toBe("image/png");
    expect(await takeSharedPhoto(storage)).toBeNull();
    expect(await takeSharedPhoto(undefined)).toBeNull();
  });
});
