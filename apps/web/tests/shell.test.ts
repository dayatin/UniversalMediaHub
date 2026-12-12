import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import headerRaw from '../src/lib/components/Header.svelte?raw';
import sidebarRaw from '../src/lib/components/Sidebar.svelte?raw';
import shellRaw from '../src/lib/components/Shell.svelte?raw';
import mediaDashboardRaw from '../src/lib/components/media/MediaDashboard.svelte?raw';
import commandPaletteRaw from '../src/lib/components/CommandPalette.svelte?raw';
import pageRaw from '../src/routes/+page.svelte?raw';
import appHtmlRaw from '../src/app.html?raw';
import platformHubRaw from '../src/lib/components/platform/PlatformHub.svelte?raw';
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

describe('Subphase 2.1.1 Single-Source Navigation Shell & Sync Invariants', () => {
	const allSvelteRaw = import.meta.glob('../src/**/*.svelte', {
		query: '?raw',
		import: 'default',
		eager: true
	}) as Record<string, string>;

	it('keeps navigation in Sidebar only without duplicating <nav> in Header or Quick Jump banner in +page', () => {
		expect(headerRaw).not.toMatch(/<nav[\s>]/);
		expect(sidebarRaw).toMatch(/<nav[\s>]/);
		expect(pageRaw).not.toContain('Quick Jump:');
	});

	it('reconciles WebSocket disconnected state with explicit Reconnect triggers instead of contradictory badges', () => {
		expect(headerRaw).toContain('Sync Paused · Reconnect');
		expect(headerRaw).toContain('wsClient.connect()');
		expect(headerRaw).not.toMatch(/>\s*Offline\s*</);

		expect(shellRaw).toContain('Reconnect Sync');
		expect(shellRaw).toContain('Sync Paused · Reconnect');
		expect(shellRaw).not.toMatch(/<Badge[^>]*>\s*Connected\s*<\/Badge>/);
	});

	it('moves developer CLI and crate architecture cards into a collapsed-by-default drawer on #platform', () => {
		expect(platformHubRaw).toContain('let showDevTools = $state(false);');
		expect(platformHubRaw).toContain('Developer &amp; API Tools');
		expect(platformHubRaw).toContain('{#if showDevTools}');
	});

	it('prevents internal requirement IDs (FR-/NFR-/ADR-/AMB-) from leaking into visible Svelte markup', () => {
		const specIdRegex = /\b(?:FR|NFR|ADR|AMB)-[A-Z0-9-]+\b/;
		const entries = Object.entries(allSvelteRaw);
		expect(entries.length).toBeGreaterThan(10);

		for (const [file, raw] of entries) {
			const withoutScripts = raw.replace(/<script[\s\S]*?<\/script>/g, '');
			const visibleMarkup = withoutScripts.replace(/<!--[\s\S]*?-->/g, '');
			expect(visibleMarkup, `Leaked spec ID found in ${file}`).not.toMatch(specIdRegex);
		}
	});
});

describe('Subphase 2.2.1 Design Tokens, Modal Focus Traps & WCAG 2.1 AA Contrast', () => {
	function relativeLuminance([r, g, b]: [number, number, number]): number {
		const [lr, lg, lb] = [r, g, b].map((c) => {
			const s = c / 255;
			return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
		});
		return 0.2126 * lr + 0.7152 * lg + 0.0722 * lb;
	}

	function contrastRatio(c1: [number, number, number], c2: [number, number, number]): number {
		const l1 = relativeLuminance(c1);
		const l2 = relativeLuminance(c2);
		return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
	}

	async function readAppCss(): Promise<string> {
		const fsMod = await import(/* @vite-ignore */ ['node', 'fs'].join(':'));
		return fsMod.readFileSync(new URL('../src/app.css', import.meta.url), 'utf-8') as string;
	}

	it('meets WCAG 2.1 AA (>= 4.5:1) contrast across all 16 resolved theme stylesheets', async () => {
		const appCssRaw = await readAppCss();
		const blockRegex = /html\[data-resolved-theme='([^']+)'\]\s*\{([^}]+)\}/g;
		const varRegex = /--umh-([a-z-]+):\s*(\d+\s+\d+\s+\d+)\s*;/g;

		const blocks = Array.from(appCssRaw.matchAll(blockRegex));
		expect(blocks.length).toBeGreaterThanOrEqual(16);

		for (const [, themeName, body] of blocks) {
			const tokens: Record<string, [number, number, number]> = {};
			for (const [, key, rgb] of body.matchAll(varRegex)) {
				const parts = rgb.trim().split(/\s+/).map(Number) as [number, number, number];
				tokens[key] = parts;
			}

			expect(contrastRatio(tokens.ink, tokens.canvas), `${themeName} ink/canvas`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens.ink, tokens.surface), `${themeName} ink/surface`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens['ink-secondary'], tokens.surface), `${themeName} secondary/surface`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens['ink-muted'], tokens.surface), `${themeName} muted/surface`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens['ink-muted'], tokens.elevated), `${themeName} muted/elevated`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens['accent-ink'], tokens.accent), `${themeName} accent-ink/accent`).toBeGreaterThanOrEqual(4.5);
			expect(contrastRatio(tokens.accent, tokens.surface), `${themeName} accent/surface`).toBeGreaterThanOrEqual(4.5);
		}
	});

	it('includes prefers-reduced-motion guards, focus-visible rings, skip link, and modal focusTrap wiring', async () => {
		const appCssRaw = await readAppCss();
		expect(appCssRaw).toContain('@media (prefers-reduced-motion: reduce)');
		expect(appCssRaw).toContain(':focus-visible');
		expect(shellRaw).toContain('Skip to main content');
		expect(pageRaw).toContain('id="main-content"');

		const allModals = import.meta.glob('../src/lib/components/**/*Modal*.svelte', {
			query: '?raw',
			import: 'default',
			eager: true
		}) as Record<string, string>;

		for (const [file, content] of Object.entries(allModals)) {
			expect(content, `${file} missing focusTrap`).toContain('use:focusTrap');
			expect(content, `${file} missing aria-modal`).toContain('aria-modal="true"');
		}
	});
});

describe('Subphase 4.1.1 Midnight Default Theme, Single Ctrl+K Search & Connect View', () => {
	it('defaults ThemeStore and app.html to Midnight dark cinema mode when no theme is saved', () => {
		const origWin = globalThis.window;
		const origDoc = globalThis.document;
		const attrs: Record<string, string> = {};
		const classes = new Set<string>();

		vi.stubGlobal('window', {
			localStorage: {
				getItem: () => null,
				setItem: vi.fn()
			},
			matchMedia: () => ({
				matches: false,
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

		themeStore.init();
		expect(themeStore.current).toBe('midnight');
		expect(themeStore.resolvedTheme).toBe('midnight');
		expect(themeStore.isDark).toBe(true);
		expect(attrs.resolvedTheme).toBe('midnight');
		expect(classes.has('dark')).toBe(true);

		expect(appHtmlRaw).toContain('data-theme="midnight"');
		expect(appHtmlRaw).toContain('data-resolved-theme="midnight"');

		vi.stubGlobal('window', origWin);
		vi.stubGlobal('document', origDoc);
	});

	it('eliminates redundant sidebar and inline catalog search bars in favor of unified Ctrl+K + contextual pills', () => {
		expect(headerRaw).toContain('Open global search and command palette');
		expect(headerRaw).toContain('Ctrl+K');
		expect(sidebarRaw).not.toContain('Search or jump to...');
		expect(sidebarRaw).not.toContain('Open quick search');

		expect(mediaDashboardRaw).not.toContain('aria-label="Search catalog"');
		expect(mediaDashboardRaw).toContain('data-testid="media-ctrl-k-pill"');
		expect(mediaDashboardRaw).toContain('4K UHD');
		expect(mediaDashboardRaw).toContain('HEVC');

		expect(commandPaletteRaw).toContain('Search Media Library for');
		expect(commandPaletteRaw).toContain('mediaStore.runUnifiedSearch');
	});

	it('renders a clean full-screen Connect & Sign-In view when unauthenticated', () => {
		expect(pageRaw).toContain('{#if auth.isAuthenticated}');
		expect(pageRaw).toContain('data-testid="unauthenticated-connect-view"');
		expect(pageRaw).toContain('<LoginForm');
		expect(pageRaw).toContain('<HubTrustModal />');
	});
});
