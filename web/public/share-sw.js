// The share target (vite.config.ts `share_target`), loaded into the
// generated service worker through Workbox `importScripts`. Another app
// shares a receipt: keep the file (and any text) in Cache Storage and open
// quick add, which takes it (src/features/capture/capture-model.ts).

const SHARE_CACHE = "saldo-share";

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
      const form = await event.request.formData();
      const cache = await caches.open(SHARE_CACHE);
      const photo = form.get("photo");
      if (photo && typeof photo !== "string") {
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
      const text = ["title", "text"]
        .map((name) => form.get(name))
        .filter((value) => typeof value === "string" && value.trim() !== "")
        .join(" ");
      if (text) await cache.put("/capture/shared-text", new Response(text));
      return Response.redirect("/capture?shared=1", 303);
    })(),
  );
});
