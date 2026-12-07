import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { toast } from '../src/lib/stores/toast.svelte';
import { auth } from '../src/lib/stores/auth.svelte';
import { themeStore, THEME_OPTIONS } from '../src/lib/stores/theme.svelte';

describe('ToastStore (Reactive Notifications)', () => {
	beforeEach(() => {
		vi.useFakeTimers();
		toast.clear();
	});

	afterEach(() => {
		vi.useRealTimers();
	});

	it('initializes with empty toasts array', () => {
		expect(toast.toasts).toEqual([]);
	});

	it('adds info, success, warning, and error toasts with correct variants', () => {
		const idInfo = toast.info('Info Title', 'Info message');
		const idSuccess = toast.success('Success Title', 'Success message');
		const idWarning = toast.warning('Warning Title');
		const idError = toast.error('Error Title', 'Fatal error');

		expect(toast.toasts.length).toBe(4);
		expect(toast.toasts[0]).toMatchObject({
			id: idInfo,
			title: 'Info Title',
			message: 'Info message',
			variant: 'info',
			durationMs: 4000
		});
		expect(toast.toasts[1].variant).toBe('success');
		expect(toast.toasts[2].variant).toBe('warning');
		expect(toast.toasts[3].variant).toBe('error');
		expect(toast.toasts[3].durationMs).toBe(6000);
	});

	it('danger method aliases error variant', () => {
		const idDanger = toast.danger('Revocation Alert', 'Client revoked');
		expect(toast.toasts.length).toBe(1);
		expect(toast.toasts[0].id).toBe(idDanger);
		expect(toast.toasts[0].variant).toBe('error');
	});

	it('auto-dismisses toasts after specified durationMs', () => {
		toast.info('Temporary Toast', undefined);
		expect(toast.toasts.length).toBe(1);

		// Advance time by 3999ms - should still be there
		vi.advanceTimersByTime(3999);
		expect(toast.toasts.length).toBe(1);

		// Advance past 4000ms - should be removed
		vi.advanceTimersByTime(2);
		expect(toast.toasts.length).toBe(0);
	});

	it('allows manual removal by ID', () => {
		const id1 = toast.info('Toast 1');
		const id2 = toast.success('Toast 2');
		expect(toast.toasts.length).toBe(2);

		toast.remove(id1);
		expect(toast.toasts.length).toBe(1);
		expect(toast.toasts[0].id).toBe(id2);
	});

	it('clears all active toasts on clear()', () => {
		toast.info('T1');
		toast.warning('T2');
		toast.error('T3');
		expect(toast.toasts.length).toBe(3);

		toast.clear();
		expect(toast.toasts.length).toBe(0);
	});
});

describe('Command Palette & Navigation Gating Logic', () => {
	beforeEach(() => {
		auth.logout();
	});

	it('filters admin actions when user is not an administrator', () => {
		// Mock actions list mirroring CommandPalette.svelte
		const mockActions = [
			{ id: 'nav-media', title: 'Go to Media Library', category: 'Navigation', adminOnly: false },
			{ id: 'nav-admin', title: 'Go to Administration Console', category: 'Navigation', adminOnly: true },
			{ id: 'act-scan', title: 'Trigger Media Library Background Scan', category: 'Admin', adminOnly: true }
		];

		const nonAdminFiltered = mockActions.filter((a) => !a.adminOnly || auth.isAdmin);
		expect(nonAdminFiltered.map((a) => a.id)).toEqual(['nav-media']);

		// Set mock admin state
		auth.account = {
			id: 'acc_admin',
			username: 'root',
			role: 'SuperAdmin',
			profiles: []
		};
		auth.accessToken = 'mock_admin_token';

		const adminFiltered = mockActions.filter((a) => !a.adminOnly || auth.isAdmin);
		expect(adminFiltered.map((a) => a.id)).toEqual(['nav-media', 'nav-admin', 'act-scan']);
	});

	it('filters commands accurately by search query keywords', () => {
		const mockActions = [
			{ id: 'nav-media', title: 'Go to Media Library', category: 'Navigation' },
			{ id: 'nav-storage', title: 'Go to Storage Studio', category: 'Navigation' },
			{ id: 'nav-files', title: 'Go to Remote Files Explorer', category: 'Navigation' },
			{ id: 'act-cache', title: 'Clear Ephemeral Transcode Caches', category: 'Admin' }
		];

		const search = (q: string) => {
			const query = q.toLowerCase().trim();
			return mockActions.filter((a) =>
				a.title.toLowerCase().includes(query) || a.category.toLowerCase().includes(query)
			);
		};

		expect(search('media').map((a) => a.id)).toEqual(['nav-media']);
		expect(search('storage').map((a) => a.id)).toEqual(['nav-storage']);
		expect(search('cache').map((a) => a.id)).toEqual(['act-cache']);
		expect(search('navigation').length).toBe(3);
		expect(search('nonexistent').length).toBe(0);
	});
});

describe('ThemeStore (Semantic Design Tokens & Native Presets)', () => {
	it('exposes all 17 accessible, colorful, and platform-native theme presets', () => {
		const ids = THEME_OPTIONS.map((t) => t.id);
		expect(ids).toEqual([
			'light',
			'warm',
			'amber-warm',
			'mint-light',
			'forest',
			'lavender-light',
			'amethyst',
			'rose-light',
			'magenta',
			'ocean',
			'crimson',
			'system-native',
			'nord',
			'midnight',
			'oled',
			'hc-light',
			'hc-dark'
		]);
		expect(THEME_OPTIONS.every((t) => /^#[0-9a-f]{6}$/i.test(t.swatch))).toBe(true);
	});

	it('resolves system-native preset against OS prefers-color-scheme and cycles all presets', () => {
		const origWin = globalThis.window;
		const origDoc = globalThis.document;
		const attrs: Record<string, string> = {};
		const classes = new Set<string>();
		const storeMap = new Map<string, string>();
		let prefersDark = true;

		vi.stubGlobal('window', {
			localStorage: {
				getItem: (k: string) => storeMap.get(k) ?? null,
				setItem: (k: string, v: string) => storeMap.set(k, v)
			},
			matchMedia: () => ({
				matches: prefersDark,
				addEventListener: vi.fn()
			})
		});
		vi.stubGlobal('document', {
			documentElement: {
				dataset: attrs,
				style: { colorScheme: '' },
				classList: {
					toggle: (cls: string, force: boolean) => {
						if (force) classes.add(cls);
						else classes.delete(cls);
					}
				}
			}
		});

		themeStore.setTheme('system-native');
		expect(themeStore.current).toBe('system-native');
		expect(themeStore.resolvedTheme).toBe('midnight');
		expect(themeStore.isDark).toBe(true);
		expect(attrs.resolvedTheme).toBe('midnight');
		expect(attrs.colorMode).toBe('dark');
		expect(classes.has('dark')).toBe(true);

		prefersDark = false;
		themeStore.setTheme('system-native');
		expect(themeStore.resolvedTheme).toBe('light');
		expect(themeStore.isDark).toBe(false);
		expect(attrs.resolvedTheme).toBe('light');
		expect(attrs.colorMode).toBe('light');
		expect(classes.has('dark')).toBe(false);

		themeStore.setTheme('oled');
		expect(themeStore.resolvedTheme).toBe('oled');
		expect(themeStore.isDark).toBe(true);
		expect(storeMap.get('umh_ui_theme')).toBe('oled');

		vi.stubGlobal('window', origWin);
		vi.stubGlobal('document', origDoc);
	});
});
