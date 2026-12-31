<script lang="ts">
	// The look of the plugins that are on. The host has already cleaned their CSS (crates/plugin-host
	// css.rs); it is set as text, never as markup. Taken down while a consent dialog is up, and
	// Ctrl+Alt+Shift+P switches every plugin off, whatever the window looks like.
	import { disablePlugins, plugins } from '$lib/plugins/plugins.svelte';

	const SAFE_VAR_NAME = /^--[\w-]+$/;
	const UNSAFE_VAR_VALUE = /[;{}<>\\\r\n]|url\s*\(|expression\s*\(|@import/i;

	function sanitizeVars(vars: Record<string, string> | undefined): string {
		if (!vars) return '';
		const out: string[] = [];
		for (const [name, raw] of Object.entries(vars)) {
			if (!SAFE_VAR_NAME.test(name) || typeof raw !== 'string') continue;
			const value = raw.trim();
			if (!value || UNSAFE_VAR_VALUE.test(value)) continue;
			out.push(`${name}:${value} !important;`);
		}
		return out.join('');
	}

	const sheets = $derived(
		plugins.guard
			? []
			: plugins.list
					.filter((p) => p.enabled && (p.css || Object.keys(p.vars ?? {}).length))
					.map((p) => {
						const vars = sanitizeVars(p.vars);
						return { id: p.id, css: `${p.css}\n${vars ? `:root{${vars}}` : ''}` };
					})
	);

	$effect(() => {
		const nodes = sheets.map(({ id, css }) => {
			const node = document.createElement('style');
			node.dataset.plugin = id;
			node.textContent = css;
			document.head.append(node);
			return node;
		});
		return () => nodes.forEach((n) => n.remove());
	});

	function onkeydown(e: KeyboardEvent) {
		if (e.ctrlKey && e.altKey && e.shiftKey && e.code === 'KeyP') {
			e.preventDefault();
			void disablePlugins();
		}
	}
</script>

<svelte:window {onkeydown} />