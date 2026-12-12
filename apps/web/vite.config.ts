import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
import pkg from './package.json';

export default defineConfig({
	plugins: [sveltekit()],
	define: {
		__UMH_APP_VERSION__: JSON.stringify(pkg.version ?? '1.0.0')
	},
	server: {
		port: 5173,
		proxy: {
			'/api': 'http://127.0.0.1:8080',
			'/health': 'http://127.0.0.1:8080'
		}
	}
});
