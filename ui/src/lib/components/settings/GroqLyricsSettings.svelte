<script lang="ts">
	import * as api from '$lib/api';
	import { currentLocale, t } from '$lib/i18n.svelte';
	import { refreshNowLyricsTranslation } from '$lib/lyrics/nowlyrics.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import * as Select from '$lib/components/ui/select';

	// The codes `translate.rs`'s TARGETS accepts, named by the platform.
	const targets = 'id en ms ja ko zh-CN zh-TW es pt fr de it ru ar hi th vi tr pl uk nl'.split(' ');
	// Catalog ids use `_` (pt_BR), the platform wants `-`.
	const names = $derived(
		new Intl.DisplayNames([currentLocale.id.replace('_', '-')], { type: 'language' })
	);
	const directions = [
		{ key: 'lyrics_translate_id_to', label: 'settings.translator.from_indonesian', fallback: 'en' },
		{ key: 'lyrics_translate_to', label: 'settings.translator.from_other', fallback: 'id' }
	] as const;

	let { settings }: { settings: Record<string, string> } = $props();
	let models = $state<string[]>([]);
	let key = $state('');
	let loading = $state(false);
	// Worded on render, so a language switch re-words it too.
	let message = $state<(() => string) | null>(null);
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
		message = null;
		try {
			models = await api.groqModels();
			if (models.length && !models.includes(settings.lyrics_translate_model ?? '')) {
				await save('lyrics_translate_model', models[0]);
			}
			const count = models.length;
			message = () => t('settings.translator.models_available', { count });
		} catch (e) {
			message = explain(e);
		} finally {
			loading = false;
		}
	}

	/** Groq's refusals in words; anything else as it came (the key is never part of it). */
	function explain(e: unknown): () => string {
		const text = String(e);
		if (text.includes('401')) return () => t('settings.translator.key_refused');
		if (text.includes('429')) return () => t('settings.translator.rate_limited');
		if (text.includes('format is invalid')) return () => t('settings.translator.not_groq_key');
		return () => text;
	}

	// Not through `save`: the key must stay out of `settings`, and a refusal has to be said.
	async function saveKey(value: string) {
		loading = true;
		message = null;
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
			message = () => t('settings.translator.key_removed');
			loading = false;
		}
	}
</script>

<div data-setting-row class="space-y-3 border-t border-border/60 px-4 py-3.5">
	<div>
		<p class="text-sm font-medium">{t('settings.translator.title')}</p>
		<p class="mt-1 text-xs leading-relaxed text-muted-foreground">{t('settings.translator.hint')}</p>
	</div>
	<div class="grid gap-2 sm:grid-cols-2">
		{#each directions as d (d.key)}
			<label class="grid gap-1 text-xs text-muted-foreground">
				<span>{t(d.label)}</span>
				{@render choice(
					t(d.label),
					settings[d.key] ?? d.fallback,
					[['off', t('settings.translator.off')], ...targets.map((code) => [code, names.of(code) ?? code])],
					(v) => save(d.key, v)
				)}
			</label>
		{/each}
	</div>
	<p class="text-[11px] text-muted-foreground">
		{t('settings.translator.same_language')}
	</p>
	<div class="grid gap-2 sm:grid-cols-2">
		<label class="grid gap-1 text-xs text-muted-foreground">
			<span>{t('settings.translator.provider')}</span>
			{@render choice(t('settings.translator.provider'), provider, [['google', 'Google Translate'], ['groq', 'Groq Console Cloud']], (v) => save('lyrics_translate_provider', v))}
		</label>
		{#if provider === 'groq'}
			<label class="grid gap-1 text-xs text-muted-foreground">
				<span>{t('settings.translator.model')}</span>
				{@render choice(
					t('settings.translator.model'),
					settings.lyrics_translate_model ?? 'openai/gpt-oss-120b',
					['openai/gpt-oss-120b', ...models.filter((m) => m !== 'openai/gpt-oss-120b')].map((m) => [m, m]),
					(v) => save('lyrics_translate_model', v)
				)}
			</label>
		{/if}
	</div>
	{#if provider === 'groq'}
		<div class="flex gap-2">
			<Input
				class="h-9 min-w-0 flex-1"
				type="password"
				placeholder={configured ? t('settings.translator.key_saved_placeholder') : 'gsk_...'}
				aria-label="Groq API key"
				autocomplete="off"
				spellcheck={false}
				bind:value={key}
			/>
			<Button
				variant="outline"
				size="sm"
				class="h-9"
				disabled={!key.trim() || loading}
				onclick={() => saveKey(key.trim())}
			>
				{t('settings.translator.save_key')}
			</Button>
			{#if configured}
				<Button
					variant="outline"
					size="sm"
					class="h-9 text-destructive hover:bg-destructive/10 hover:text-destructive"
					disabled={loading}
					onclick={() => saveKey('')}
				>
					{t('common.remove')}
				</Button>
			{/if}
		</div>
		{#if configured && !key}<p class="text-[11px] text-muted-foreground">{t('settings.translator.key_configured')}</p>{/if}
		{#if message}<p class="text-[11px] text-muted-foreground">{message()}</p>{/if}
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