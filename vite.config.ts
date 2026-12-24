import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [svelte()],
	clearScreen: false,
	server: { host: '127.0.0.1', port: 5180, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
	build: { target: ['chrome111', 'safari16'] }
});
