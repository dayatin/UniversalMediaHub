import { describe, it, expect, vi } from 'vitest';
import { registerPwaServiceWorker, subscribeConnectivity } from './pwa';

describe('Subphase 6.1.1: Installable PWA & Connectivity Helpers', () => {
	it('registers /sw.js when navigator.serviceWorker is available', async () => {
		const register = vi.fn().mockResolvedValue({ scope: '/' });
		vi.stubGlobal('window', {});
		vi.stubGlobal('navigator', { serviceWorker: { register }, onLine: true });

		const ok = await registerPwaServiceWorker();
		expect(ok).toBe(true);
		expect(register).toHaveBeenCalledWith('/sw.js', { scope: '/' });

		vi.unstubAllGlobals();
	});

	it('registerPwaServiceWorker degrades safely when serviceWorker is unavailable', async () => {
		vi.stubGlobal('window', {});
		vi.stubGlobal('navigator', {});
		const ok = await registerPwaServiceWorker();
		expect(ok).toBe(false);
		vi.unstubAllGlobals();
	});

	it('subscribeConnectivity notifies online/offline transitions and cleans up listeners', () => {
		const listeners: Record<string, () => void> = {};
		const addEventListener = vi.fn((ev: string, cb: () => void) => {
			listeners[ev] = cb;
		});
		const removeEventListener = vi.fn();
		vi.stubGlobal('window', { addEventListener, removeEventListener });
		vi.stubGlobal('navigator', { onLine: true });

		const states: boolean[] = [];
		const unsub = subscribeConnectivity((online) => states.push(online));
		expect(states).toEqual([true]);

		listeners['offline']?.();
		listeners['online']?.();
		expect(states).toEqual([true, false, true]);

		unsub();
		expect(removeEventListener).toHaveBeenCalledTimes(2);
		vi.unstubAllGlobals();
	});
});
