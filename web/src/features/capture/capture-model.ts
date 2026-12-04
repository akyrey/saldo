// Quick capture (Phase 15): what the quick-add screen sends, and the file a
// share from another app left for it (public/share-sw.js).
import type { components } from "@/api/schema";

export type CaptureProposal = components["schemas"]["CaptureProposal"];
export type CaptureRequest = components["schemas"]["QuickCaptureRequest"];

/** Choices made on the screen; empty strings mean "as proposed". */
export interface CaptureChoices {
  accountId: string;
  categoryId: string;
  description: string;
}

export const NO_CHOICES: CaptureChoices = { accountId: "", categoryId: "", description: "" };

/** The request for a line and the screen's choices. */
export function captureRequest(text: string, choices: CaptureChoices): CaptureRequest {
  const request: CaptureRequest = { text: text.trim() };
  if (choices.accountId) request.account_id = choices.accountId;
  if (choices.categoryId) request.category_id = choices.categoryId;
  if (choices.description.trim()) request.description = choices.description.trim();
  return request;
}

/** The same request as a multipart form with the photo. */
export function captureForm(request: CaptureRequest, photo: File): FormData {
  const form = new FormData();
  for (const [name, value] of Object.entries(request)) {
    if (typeof value === "string" && value !== "") form.append(name, value);
  }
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
export const SHARED_TEXT = "/capture/shared-text";

export interface Shared {
  photo: File | null;
  text: string;
}

/** Takes what another app shared (and forgets it), if anything. */
export async function takeShared(
  storage: CacheStorage | undefined = globalThis.caches,
): Promise<Shared> {
  if (!storage) return { photo: null, text: "" };
  const cache = await storage.open(SHARE_CACHE);
  const [photoResponse, textResponse] = await Promise.all([
    cache.match(SHARED_PHOTO),
    cache.match(SHARED_TEXT),
  ]);
  await Promise.all([cache.delete(SHARED_PHOTO), cache.delete(SHARED_TEXT)]);
  let photo: File | null = null;
  if (photoResponse) {
    const blob = await photoResponse.blob();
    const name = decodeURIComponent(photoResponse.headers.get("x-filename") ?? "") || "shared";
    const type = photoResponse.headers.get("content-type") ?? blob.type;
    photo = new File([blob], name, { type });
  }
  return { photo, text: textResponse ? (await textResponse.text()).trim() : "" };
}
