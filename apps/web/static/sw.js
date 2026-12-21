// Universal Media Hub (UMH) — Installable PWA Service Worker (`Subphase 6.1.1`).
// Caches app-shell static assets only; never intercepts or caches authenticated /api/ or media byte streams.

const CACHE_NAME = 'umh-pwa-shell-v1';
const APP_SHELL_URLS = ['/', '/manifest.webmanifest', '/favicon.svg'];

self.addEventListener('install', (event) => {
	event.waitUntil(
		caches
			.open(CACHE_NAME)
			.then((cache) => cache.addAll(APP_SHELL_URLS))
			.then(() => self.skipWaiting())
	);
});

self.addEventListener('activate', (event) => {
	event.waitUntil(
		caches
			.keys()
			.then((keys) =>
				Promise.all(keys.filter((key) => key !== CACHE_NAME).map((key) => caches.delete(key)))
			)
			.then(() => self.clients.claim())
	);
});

self.addEventListener('fetch', (event) => {
	const req = event.request;
	if (req.method !== 'GET') return;

	const url = new URL(req.url);
	// Never cache API calls, range media streams, or cross-origin requests.
	if (
		url.origin !== self.location.origin ||
		url.pathname.startsWith('/api/') ||
		req.headers.has('range')
	) {
		return;
	}

	event.respondWith(
		fetch(req)
			.then((response) => {
				if (response.ok && response.type === 'basic') {
					const clone = response.clone();
					caches.open(CACHE_NAME).then((cache) => cache.put(req, clone));
				}
				return response;
			})
			.catch(() => caches.match(req).then((cached) => cached || caches.match('/')))
	);
});
