/**
 * PWA Service Worker registration and browser online/offline connectivity helpers (`Subphase 6.1.1`).
 */

export async function registerPwaServiceWorker(): Promise<boolean> {
	if (typeof window === 'undefined' || typeof navigator === 'undefined') {
		return false;
	}
	if (!('serviceWorker' in navigator)) {
		return false;
	}
	try {
		await navigator.serviceWorker.register('/sw.js', { scope: '/' });
		return true;
	} catch {
		return false;
	}
}

export function subscribeConnectivity(onChange: (online: boolean) => void): () => void {
	if (typeof window === 'undefined') {
		return () => {};
	}
	const handleOnline = () => onChange(true);
	const handleOffline = () => onChange(false);
	window.addEventListener('online', handleOnline);
	window.addEventListener('offline', handleOffline);
	onChange(typeof navigator !== 'undefined' ? navigator.onLine : true);
	return () => {
		window.removeEventListener('online', handleOnline);
		window.removeEventListener('offline', handleOffline);
	};
}
