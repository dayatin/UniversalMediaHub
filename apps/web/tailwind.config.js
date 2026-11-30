/** @type {import('tailwindcss').Config} */
export default {
	content: ['./src/**/*.{html,js,svelte,ts}'],
	darkMode: 'class',
	theme: {
		extend: {
			colors: {
				umh: {
					bg: '#090d16',
					card: '#111827',
					border: '#1f293d',
					muted: '#6b7280',
					accent: '#3b82f6',
					accentHover: '#2563eb',
					gold: '#f59e0b',
					danger: '#ef4444',
					success: '#10b981'
				}
			}
		}
	},
	plugins: []
};
