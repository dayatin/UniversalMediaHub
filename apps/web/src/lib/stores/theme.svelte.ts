/**
 * Reactive Svelte 5 UI Theme & Accessibility Token Controller (`Stage 2.1.1` + Rich Color Palette Expansion).
 * Supports native OS preference following (`system-native`), vibrant color themes (Green, Purple,
 * Magenta, Warm Amber, Ocean Teal, Crimson), OLED pure black, and WCAG AAA high-contrast presets.
 */

export type ThemeId =
	| 'light'
	| 'warm'
	| 'amber-warm'
	| 'mint-light'
	| 'forest'
	| 'lavender-light'
	| 'amethyst'
	| 'rose-light'
	| 'magenta'
	| 'ocean'
	| 'crimson'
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
	swatch: string;
	followsSystem?: boolean;
}

export const THEME_OPTIONS: ThemeOption[] = [
	{
		id: 'light',
		label: 'Daylight Clean',
		shortLabel: 'Light',
		description: 'Crisp porcelain light surfaces with slate blue accents',
		isDark: false,
		swatch: '#2563eb'
	},
	{
		id: 'warm',
		label: 'Warm Paper',
		shortLabel: 'Warm',
		description: 'Low-glare warm alabaster paper tones for daytime comfort',
		isDark: false,
		swatch: '#b45309'
	},
	{
		id: 'amber-warm',
		label: 'Amber Sunset (Warm Dark)',
		shortLabel: 'Amber Warm',
		description: 'Cozy espresso-bronze dark surfaces with golden amber highlights',
		isDark: true,
		swatch: '#f59e0b'
	},
	{
		id: 'mint-light',
		label: 'Sage Botanical (Light Green)',
		shortLabel: 'Sage Green',
		description: 'Refreshing sage-tinted light surfaces with forest emerald accents',
		isDark: false,
		swatch: '#059669'
	},
	{
		id: 'forest',
		label: 'Emerald Forest (Dark Green)',
		shortLabel: 'Forest Green',
		description: 'Deep botanical dark green canvas with bright emerald controls',
		isDark: true,
		swatch: '#10b981'
	},
	{
		id: 'lavender-light',
		label: 'Soft Lavender (Light Purple)',
		shortLabel: 'Lavender',
		description: 'Clean lavender mist surfaces with royal violet accents',
		isDark: false,
		swatch: '#7c3aed'
	},
	{
		id: 'amethyst',
		label: 'Royal Amethyst (Dark Purple)',
		shortLabel: 'Purple',
		description: 'Studio dark plum-violet palette with luminous purple accents',
		isDark: true,
		swatch: '#a855f7'
	},
	{
		id: 'rose-light',
		label: 'Blush Rose (Light Magenta)',
		shortLabel: 'Rose Pink',
		description: 'Soft rose-pearl light backdrop with vivid magenta highlights',
		isDark: false,
		swatch: '#db2777'
	},
	{
		id: 'magenta',
		label: 'Magenta Pulse (Dark Magenta)',
		shortLabel: 'Magenta',
		description: 'Deep velvet dark canvas with vibrant neon magenta accents',
		isDark: true,
		swatch: '#ec4899'
	},
	{
		id: 'ocean',
		label: 'Deep Ocean (Dark Teal)',
		shortLabel: 'Ocean Teal',
		description: 'Abyssal cyan-teal dark surfaces built for calm evening viewing',
		isDark: true,
		swatch: '#14b8a6'
	},
	{
		id: 'crimson',
		label: 'Cinema Crimson (Dark Red)',
		shortLabel: 'Crimson',
		description: 'Classic velvet theater dark burgundy with vibrant ruby accents',
		isDark: true,
		swatch: '#f43f5e'
	},
	{
		id: 'system-native',
		label: 'Native OS (Auto)',
		shortLabel: 'Auto OS',
		description: 'Synchronizes automatically with Windows, macOS, or Linux dark/light mode',
		isDark: false,
		swatch: '#64748b',
		followsSystem: true
	},
	{
		id: 'nord',
		label: 'Nordic Frost',
		shortLabel: 'Nordic',
		description: 'Modern Arctic slate dark palette with balanced cool contrast',
		isDark: true,
		swatch: '#88c0d0'
	},
	{
		id: 'midnight',
		label: 'Midnight Slate',
		shortLabel: 'Midnight',
		description: 'Deep navy-slate studio dark workspace with elevated card separation',
		isDark: true,
		swatch: '#3b82f6'
	},
	{
		id: 'oled',
		label: 'OLED Cinema Black',
		shortLabel: 'OLED',
		description: 'True #000000 pixel-off canvas tailored for AMOLED and HDR panels',
		isDark: true,
		swatch: '#1f6feb'
	},
	{
		id: 'hc-light',
		label: 'High Contrast Light (AAA)',
		shortLabel: 'HC Light',
		description: 'Pure white canvas, maximum black ink, and bold focus boundaries',
		isDark: false,
		swatch: '#1d4ed8'
	},
	{
		id: 'hc-dark',
		label: 'High Contrast Dark (AAA)',
		shortLabel: 'HC Dark',
		description: 'Obsidian canvas with pure white typography and cyan focus borders',
		isDark: true,
		swatch: '#38bdf8'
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
	current = $state<ThemeId>('midnight');
	systemDark = $state<boolean>(true);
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
		this.apply(valid && saved ? saved : 'midnight', false);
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
