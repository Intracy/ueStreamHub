self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) =>
  event.waitUntil(self.clients.claim()),
);
// Never serve cached control state or media.
self.addEventListener("fetch", (event) =>
  event.respondWith(fetch(event.request)),
);
