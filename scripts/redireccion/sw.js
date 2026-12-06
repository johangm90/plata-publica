// El sitio se mudó a platapublica.pages.dev: este guion se retira y borra lo guardado.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil((async () => {
  for (const k of await caches.keys()) await caches.delete(k);
  await self.registration.unregister();
  for (const c of await clients.matchAll({ type: 'window' })) c.navigate(c.url);
})()));
