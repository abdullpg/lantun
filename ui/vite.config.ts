// vite.config.ts
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	// What the updater compares a release's publish date with.
	define: { __BUILD_TIME__: Date.now() },
	server: {
		port: 5183,
		strictPort: true,
		// Transformed before the window asks, so the first load after `cargo tauri dev` is not the
		// long one.
		warmup: { clientFiles: ['./src/routes/+layout.svelte', './src/routes/+page.svelte'] }
	},
	// Not Kit's `alias` option (deprecated); the matching types are `paths` in tsconfig.json.
	resolve: { alias: { $lib: '/src/lib' } },
	plugins: [
		{
			name: 'limusic-dev-referrer-policy',
			configureServer(server) {
				server.middlewares.use((_req, res, next) => {
					res.setHeader('Referrer-Policy', 'no-referrer');
					next();
				});
			}
		},
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) => filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// SPA fallback so the dynamic /playlist/[id] route resolves on direct load. context/18.
			adapter: adapter({ fallback: 'index.html' })
		})
	]
});
