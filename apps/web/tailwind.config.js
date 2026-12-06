/** @type {import('tailwindcss').Config} */
export default {
	content: ['./src/**/*.{html,js,svelte,ts}'],
	darkMode: ['class', '[data-color-mode="dark"]'],
	theme: {
		extend: {
			colors: {
				canvas: 'rgb(var(--umh-canvas) / <alpha-value>)',
				surface: {
					DEFAULT: 'rgb(var(--umh-surface) / <alpha-value>)',
					elevated: 'rgb(var(--umh-elevated) / <alpha-value>)',
					inset: 'rgb(var(--umh-inset) / <alpha-value>)'
				},
				edge: {
					DEFAULT: 'rgb(var(--umh-border) / <alpha-value>)',
					strong: 'rgb(var(--umh-border-strong) / <alpha-value>)'
				},
				ink: {
					DEFAULT: 'rgb(var(--umh-ink) / <alpha-value>)',
					secondary: 'rgb(var(--umh-ink-secondary) / <alpha-value>)',
					muted: 'rgb(var(--umh-ink-muted) / <alpha-value>)'
				},
				accent: {
					DEFAULT: 'rgb(var(--umh-accent) / <alpha-value>)',
					hover: 'rgb(var(--umh-accent-hover) / <alpha-value>)',
					ink: 'rgb(var(--umh-accent-ink) / <alpha-value>)',
					soft: 'rgb(var(--umh-accent-soft) / <alpha-value>)'
				},
				status: {
					success: 'rgb(var(--umh-success) / <alpha-value>)',
					warning: 'rgb(var(--umh-warning) / <alpha-value>)',
					danger: 'rgb(var(--umh-danger) / <alpha-value>)',
					info: 'rgb(var(--umh-info) / <alpha-value>)'
				},
				umh: {
					bg: 'rgb(var(--umh-canvas) / <alpha-value>)',
					card: 'rgb(var(--umh-surface) / <alpha-value>)',
					border: 'rgb(var(--umh-border) / <alpha-value>)',
					muted: 'rgb(var(--umh-ink-muted) / <alpha-value>)',
					accent: 'rgb(var(--umh-accent) / <alpha-value>)',
					accentHover: 'rgb(var(--umh-accent-hover) / <alpha-value>)',
					gold: 'rgb(var(--umh-warning) / <alpha-value>)',
					danger: 'rgb(var(--umh-danger) / <alpha-value>)',
					success: 'rgb(var(--umh-success) / <alpha-value>)'
				}
			}
		}
	},
	plugins: []
};
