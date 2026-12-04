import { describe, expect, it } from "vitest";
import {
  bookedSummary,
  captureForm,
  captureRequest,
  NO_CHOICES,
  SHARED_PHOTO,
  SHARED_TEXT,
  takeShared,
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
      captureRequest("4.50 caffè", { accountId: "a1", categoryId: "c1", description: " Bar " }),
    ).toEqual({ text: "4.50 caffè", account_id: "a1", category_id: "c1", description: "Bar" });
  });

  it("builds the multipart form with the photo", () => {
    const photo = new File(["x"], "r.jpg", { type: "image/jpeg" });
    const form = captureForm({ text: "4 bar", account_id: "a1" }, photo);
    expect(form.get("text")).toBe("4 bar");
    expect(form.get("account_id")).toBe("a1");
    expect((form.get("photo") as File).name).toBe("r.jpg");
  });

  it("summarises what was booked", () => {
    expect(bookedSummary(PROPOSAL)).toBe("4.50 EUR to caffè");
    expect(bookedSummary({ ...PROPOSAL, kind: "deposit" })).toBe("4.50 EUR from caffè");
  });

  it("takes a shared photo and text once", async () => {
    const storage = fakeCaches({
      [SHARED_PHOTO]: new Response(new Blob(["img"], { type: "image/png" }), {
        headers: {
          "content-type": "image/png",
          "x-filename": encodeURIComponent("scontrino 1.png"),
        },
      }),
      [SHARED_TEXT]: new Response(" 12 farmacia "),
    });
    const first = await takeShared(storage);
    expect(first.photo?.name).toBe("scontrino 1.png");
    expect(first.photo?.type).toBe("image/png");
    expect(first.text).toBe("12 farmacia");
    expect(await takeShared(storage)).toEqual({ photo: null, text: "" });
    expect(await takeShared(undefined)).toEqual({ photo: null, text: "" });
  });
});
