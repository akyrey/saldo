// The share target (vite.config.ts `share_target`), loaded into the
// generated service worker through Workbox `importScripts`. Another app
// shares a receipt: keep the file in Cache Storage and open quick add, which
// takes it (src/features/capture/capture-model.ts). Nothing is saved until
// the member presses Save there.

const SHARE_CACHE = "saldo-share";
// The attachment limit; a larger file is not kept.
const MAX_BYTES = 20 * 1024 * 1024;

/** A share comes from the system; a form on another site sends its Origin. */
function fromAnotherSite(request) {
  const origin = request.headers.get("origin");
  return origin !== null && origin !== "null" && origin !== self.location.origin;
}

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (
    event.request.method !== "POST" ||
    url.origin !== self.location.origin ||
    url.pathname !== "/capture/share"
  ) {
    return;
  }
  event.respondWith(
    (async () => {
      if (fromAnotherSite(event.request)) return Response.redirect("/capture", 303);
      const form = await event.request.formData();
      const photo = form.get("photo");
      if (photo && typeof photo !== "string" && photo.size <= MAX_BYTES) {
        const cache = await caches.open(SHARE_CACHE);
        await cache.put(
          "/capture/shared-photo",
          new Response(photo, {
            headers: {
              "content-type": photo.type || "application/octet-stream",
              "x-filename": encodeURIComponent(photo.name || "shared"),
            },
          }),
        );
      }
      return Response.redirect("/capture?shared=1", 303);
    })(),
  );
});
