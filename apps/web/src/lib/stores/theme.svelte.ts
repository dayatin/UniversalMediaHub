/**
 * Reactive Svelte 5 UI Theme & Accessibility Token Controller (`Stage 2.1.1`).
 * Supports native OS preference following (`system-native`), modern light/dark palettes,
 * OLED pure black, and WCAG AAA high-contrast presets persisted in localStorage.
 */

export type ThemeId =
	| 'light'
	| 'warm'
	| 'system-native'
	| 'nord'
	| 'midnight'
	| 'oled'
	| 'hc-light'
	| 'hc-dark';

export type ResolvedThemeId = Exclude<ThemeId, 'system-native'>;

export interface ThemeOption {
	id: ThemeId;
	label: string;
	shortLabel: string;
	description: string;
	isDark: boolean;
	followsSystem?: boolean;
}

export const THEME_OPTIONS: ThemeOption[] = [
	{
		id: 'light',
		label: 'Daylight Clean',
		shortLabel: 'Light',
		description: 'Crisp porcelain light surfaces with high-contrast slate typography',
		isDark: false
	},
	{
		id: 'warm',
		label: 'Warm Paper',
		shortLabel: 'Warm',
		description: 'Low-glare warm alabaster tones engineered for relaxed daytime reading',
		isDark: false
	},
	{
		id: 'system-native',
		label: 'Native OS (Auto)',
		shortLabel: 'Auto OS',
		description: 'Synchronizes automatically with Windows, macOS, or Linux dark/light mode',
		isDark: false,
		followsSystem: true
	},
	{
		id: 'nord',
		label: 'Nordic Frost',
		shortLabel: 'Nordic',
		description: 'Modern Arctic slate dark palette with balanced cool contrast',
		isDark: true
	},
	{
		id: 'midnight',
		label: 'Midnight Slate',
		shortLabel: 'Midnight',
		description: 'Deep navy-slate studio dark workspace with elevated card separation',
		isDark: true
	},
	{
		id: 'oled',
		label: 'OLED Cinema Black',
		shortLabel: 'OLED',
		description: 'True #000000 pixel-off canvas tailored for AMOLED and HDR panels',
		isDark: true
	},
	{
		id: 'hc-light',
		label: 'High Contrast Light (AAA)',
		shortLabel: 'HC Light',
		description: 'Pure white canvas, maximum black ink, and bold focus boundaries',
		isDark: false
	},
	{
		id: 'hc-dark',
		label: 'High Contrast Dark (AAA)',
		shortLabel: 'HC Dark',
		description: 'Obsidian canvas with pure white typography and cyan focus borders',
		isDark: true
	}
];

const STORAGE_KEY = 'umh_ui_theme';

function detectSystemDark(): boolean {
	if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
		return false;
	}
	return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

class ThemeStore {
	current = $state<ThemeId>('light');
	systemDark = $state<boolean>(false);
	private mediaQueryListenerAttached = false;

	activeOption = $derived.by(
		() => THEME_OPTIONS.find((t) => t.id === this.current) ?? THEME_OPTIONS[0]
	);

	resolvedTheme = $derived.by<ResolvedThemeId>(() => {
		if (this.current === 'system-native') {
			return this.systemDark ? 'midnight' : 'light';
		}
		return this.current;
	});

	isDark = $derived.by(() => {
		const opt = THEME_OPTIONS.find((t) => t.id === this.resolvedTheme);
		return opt ? opt.isDark : false;
	});

	init(): void {
		if (typeof window === 'undefined') return;
		this.systemDark = detectSystemDark();
		this.attachMediaListener();
		const saved = window.localStorage.getItem(STORAGE_KEY) as ThemeId | null;
		const valid = THEME_OPTIONS.some((t) => t.id === saved);
		this.apply(valid && saved ? saved : 'light', false);
	}

	setTheme(id: ThemeId): void {
		this.apply(id, true);
	}

	cycleTheme(): void {
		const idx = THEME_OPTIONS.findIndex((t) => t.id === this.current);
		const next = THEME_OPTIONS[(idx + 1) % THEME_OPTIONS.length];
		this.setTheme(next.id);
	}

	private attachMediaListener(): void {
		if (
			this.mediaQueryListenerAttached ||
			typeof window === 'undefined' ||
			typeof window.matchMedia !== 'function'
		) {
			return;
		}
		const mql = window.matchMedia('(prefers-color-scheme: dark)');
		const onChange = (e: MediaQueryListEvent) => {
			this.systemDark = e.matches;
			if (this.current === 'system-native') {
				this.syncDomAttributes('system-native');
			}
		};
		if (typeof mql.addEventListener === 'function') {
			mql.addEventListener('change', onChange);
			this.mediaQueryListenerAttached = true;
		}
	}

	private syncDomAttributes(id: ThemeId): void {
		if (typeof document === 'undefined') return;
		const resolved: ResolvedThemeId =
			id === 'system-native' ? (this.systemDark ? 'midnight' : 'light') : id;
		const resolvedOpt = THEME_OPTIONS.find((t) => t.id === resolved) ?? THEME_OPTIONS[0];
		const root = document.documentElement;
		root.dataset.theme = id;
		root.dataset.resolvedTheme = resolved;
		root.dataset.colorMode = resolvedOpt.isDark ? 'dark' : 'light';
		root.classList.toggle('dark', resolvedOpt.isDark);
		root.style.colorScheme = resolvedOpt.isDark ? 'dark' : 'light';
	}

	private apply(id: ThemeId, persist: boolean): void {
		this.current = id;
		if (id === 'system-native') {
			this.systemDark = detectSystemDark();
		}
		this.syncDomAttributes(id);
		if (persist && typeof window !== 'undefined') {
			window.localStorage.setItem(STORAGE_KEY, id);
		}
	}
}

export const themeStore = new ThemeStore();
