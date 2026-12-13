// Quick capture (Phase 15): what the quick-add screen sends, and the file a
// share from another app left for it (public/share-sw.js).
import type { components } from "@/api/schema";

export type CaptureProposal = components["schemas"]["CaptureProposal"];
export type CaptureRequest = components["schemas"]["QuickCaptureRequest"];

/**
 * Choices made on the screen; empty strings mean "as proposed", and so does
 * `tagIds: null` (an empty list means "no tags").
 */
export interface CaptureChoices {
  accountId: string;
  categoryId: string;
  budgetId: string;
  tagIds: string[] | null;
  description: string;
}

export const NO_CHOICES: CaptureChoices = {
  accountId: "",
  categoryId: "",
  budgetId: "",
  tagIds: null,
  description: "",
};

/** The request for a line and the screen's choices. */
export function captureRequest(text: string, choices: CaptureChoices): CaptureRequest {
  const request: CaptureRequest = { text: text.trim() };
  if (choices.accountId) request.account_id = choices.accountId;
  if (choices.categoryId) request.category_id = choices.categoryId;
  if (choices.budgetId) request.budget_id = choices.budgetId;
  if (choices.tagIds) request.tag_ids = choices.tagIds;
  if (choices.description.trim()) request.description = choices.description.trim();
  return request;
}

/**
 * The same request as a multipart form with the photo. Tags go one part
 * each; a single empty part means "no tags".
 */
export function captureForm(request: CaptureRequest, photo: File): FormData {
  const form = new FormData();
  for (const [name, value] of Object.entries(request)) {
    if (typeof value === "string" && value !== "") form.append(name, value);
  }
  const tags = request.tag_ids;
  if (tags) for (const tag of tags.length > 0 ? tags : [""]) form.append("tag_ids", tag);
  form.append("photo", photo, photo.name);
  return form;
}

/** One line saying what was booked, for the confirmation. */
export function bookedSummary(proposal: CaptureProposal): string {
  const direction = proposal.kind === "deposit" ? "from" : "to";
  return `${proposal.amount} ${proposal.currency} ${direction} ${proposal.payee.name}`;
}

// Where the service worker keeps a shared file until this screen takes it.
export const SHARE_CACHE = "saldo-share";
export const SHARED_PHOTO = "/capture/shared-photo";

/**
 * Takes the file another app shared (and forgets it), if any. Shared text is
 * ignored: the line is always typed here, so a page that posts to the share
 * address cannot fill it in.
 */
export async function takeSharedPhoto(
  storage: CacheStorage | undefined = globalThis.caches,
): Promise<File | null> {
  if (!storage) return null;
  const cache = await storage.open(SHARE_CACHE);
  const response = await cache.match(SHARED_PHOTO);
  await cache.delete(SHARED_PHOTO);
  if (!response) return null;
  const blob = await response.blob();
  const name = decodeURIComponent(response.headers.get("x-filename") ?? "") || "shared";
  const type = response.headers.get("content-type") ?? blob.type;
  return new File([blob], name, { type });
}
