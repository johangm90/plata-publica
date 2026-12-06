// Guarda cada página visitada para poder abrirla sin conexión.
const C = 'plata-v2';
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(clients.claim()));
self.addEventListener('fetch', e => {
  const r = e.request;
  if (r.method !== 'GET' || new URL(r.url).origin !== location.origin) return;
  e.respondWith(
    fetch(r).then(x => {
      const copia = x.clone();
      caches.open(C).then(k => k.put(r, copia));
      return x;
    }).catch(() => caches.match(r, { ignoreSearch: true }))
  );
});
