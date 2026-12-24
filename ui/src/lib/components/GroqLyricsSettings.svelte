<script lang="ts">
	import * as api from '$lib/api';
	import { refreshNowLyricsTranslation } from '$lib/nowlyrics.svelte';
	import * as Select from '$lib/components/ui/select';

	// The codes `translate.rs`'s TARGETS accepts, named by the platform.
	const targets = 'id en ms ja ko zh-CN zh-TW es pt fr de it ru ar hi th vi tr pl uk nl'.split(' ');
	const names = new Intl.DisplayNames(['id'], { type: 'language' });
	const directions = [
		{ key: 'lyrics_translate_id_to', label: 'Lirik Indonesia ke', fallback: 'en' },
		{ key: 'lyrics_translate_to', label: 'Lirik bahasa lain ke', fallback: 'id' }
	];

	let { settings }: { settings: Record<string, string> } = $props();
	let models = $state<string[]>([]);
	let key = $state('');
	let loading = $state(false);
	let message = $state('');
	let autoLoaded = $state(false);

	const provider = $derived(settings.lyrics_translate_provider ?? 'google');
	const configured = $derived(settings.groq_api_key_configured === 'true');

	$effect(() => {
		if (provider === 'groq' && configured && !autoLoaded) {
			autoLoaded = true;
			loadModels();
		}
	});

	async function save(keyName: string, value: string) {
		settings[keyName] = value;
		await api.setSetting(keyName, value);
		if ([
				'lyrics_translate_provider',
				'lyrics_translate_model',
				'lyrics_translate_to',
				'lyrics_translate_id_to'
			].includes(keyName)) {
			refreshNowLyricsTranslation();
		}
	}

	async function loadModels() {
		loading = true;
		message = '';
		try {
			models = await api.groqModels();
			if (models.length && !models.includes(settings.lyrics_translate_model ?? '')) {
				await save('lyrics_translate_model', models[0]);
			}
			message = `${models.length} model tersedia`;
		} catch (e) {
			message = explain(e);
		} finally {
			loading = false;
		}
	}

	/** Groq's refusals in words; anything else as it came (the key is never part of it). */
	function explain(e: unknown): string {
		const text = String(e);
		if (text.includes('401')) return 'Groq menolak key ini. Periksa lagi di console.groq.com/keys.';
		if (text.includes('429')) return 'Batas pemakaian Groq tercapai. Coba lagi sebentar.';
		if (text.includes('format is invalid'))
			return 'Ini bukan key Groq. Key Groq diawali gsk_ (dibuat di console.groq.com), bukan key Grok/xAI.';
		return text;
	}

	// Not through `save`: the key must stay out of `settings`, and a refusal has to be said.
	async function saveKey(value: string) {
		loading = true;
		message = '';
		try {
			await api.setSetting('groq_api_key', value);
		} catch (e) {
			message = explain(e);
			loading = false;
			return;
		}
		key = '';
		models = [];
		autoLoaded = true;
		settings.groq_api_key_configured = value ? 'true' : 'false';
		refreshNowLyricsTranslation();
		if (value) await loadModels();
		else {
			message = 'Key dihapus dari perangkat ini.';
			loading = false;
		}
	}
</script>

<div class="space-y-3 border-t border-border/60 px-4 py-3.5">
	<div>
		<p class="text-sm font-medium">Penerjemah lirik</p>
		<p class="mt-1 text-xs leading-relaxed text-muted-foreground">
			Google tanpa key, hanya menerima teks lirik. Groq memakai API key Anda (disimpan terenkripsi)
			dan menerima lirik beserta judul, artis, dan album agar lebih akurat.
		</p>
	</div>
	<div class="grid gap-2 sm:grid-cols-2">
		{#each directions as d (d.key)}
			<label class="grid gap-1 text-xs text-muted-foreground">
				<span>{d.label}</span>
				{@render choice(
					d.label,
					settings[d.key] ?? d.fallback,
					[['off', 'Tidak diterjemahkan'], ...targets.map((code) => [code, names.of(code) ?? code])],
					(v) => save(d.key, v)
				)}
			</label>
		{/each}
	</div>
	<p class="text-[11px] text-muted-foreground">
		Lirik yang bahasanya sudah sama dengan tujuan tidak diterjemahkan.
	</p>
	<div class="grid gap-2 sm:grid-cols-2">
		<label class="grid gap-1 text-xs text-muted-foreground">
			<span>Provider</span>
			{@render choice('Provider', provider, [['google', 'Google Translate'], ['groq', 'Groq Console Cloud']], (v) => save('lyrics_translate_provider', v))}
		</label>
		{#if provider === 'groq'}
			<label class="grid gap-1 text-xs text-muted-foreground">
				<span>Model</span>
				{@render choice(
					'Model',
					settings.lyrics_translate_model ?? 'openai/gpt-oss-120b',
					['openai/gpt-oss-120b', ...models.filter((m) => m !== 'openai/gpt-oss-120b')].map((m) => [m, m]),
					(v) => save('lyrics_translate_model', v)
				)}
			</label>
		{/if}
	</div>
	{#if provider === 'groq'}
		<div class="flex gap-2">
			<input
				class="h-9 min-w-0 flex-1 rounded-md border bg-background px-2 text-sm text-foreground"
				type="password"
				placeholder={configured ? 'API key tersimpan — isi untuk mengganti' : 'gsk_...'}
				autocomplete="off"
				spellcheck="false"
				bind:value={key}
			/>
			<button
				class="h-9 rounded-md border px-3 text-xs font-medium hover:bg-muted disabled:opacity-50"
				disabled={!key.trim() || loading}
				onclick={() => saveKey(key.trim())}
			>
				Simpan & model
			</button>
			{#if configured}
				<button
					class="h-9 rounded-md border px-3 text-xs font-medium text-destructive hover:bg-destructive/10 disabled:opacity-50"
					disabled={loading}
					onclick={() => saveKey('')}
				>
					Hapus
				</button>
			{/if}
		</div>
		{#if configured && !key}<p class="text-[11px] text-muted-foreground">API key sudah dikonfigurasi.</p>{/if}
		{#if message}<p class="text-[11px] text-muted-foreground">{message}</p>{/if}
	{/if}
</div>

{#snippet choice(label: string, value: string, options: string[][], pick: (v: string) => void)}
	<Select.Root type="single" {value} onValueChange={pick}>
		<Select.Trigger class="w-full text-sm text-foreground" aria-label={label}>
			<span class="min-w-0 flex-1 truncate text-left">{options.find((o) => o[0] === value)?.[1] ?? value}</span>
		</Select.Trigger>
		<Select.Content class="max-h-72">
			{#each options as [id, name] (id)}<Select.Item value={id} label={name}>{name}</Select.Item>{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
