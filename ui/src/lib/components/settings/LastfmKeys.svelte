<script lang="ts">
	// Shown in the Scrobbling tab on a build that carries no Last.fm API key: where to make one, and
	// the two fields it goes in. Saving goes straight on to the browser sign-in.
	import * as api from '$lib/api';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { connectLastfm, lastfm } from '$lib/integrations/lastfm.svelte';
	import { toast } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	const CREATE = 'https://www.last.fm/api/account/create';
	let key = $state('');
	let secret = $state('');
	let saving = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		saving = true;
		try {
			await api.lastfmSetKeys(key, secret);
			lastfm.configured = true;
			void connectLastfm();
		} catch (err) {
			toast.error(String(err) === 'bad-keys' ? t('settings.scrobbling.keys_bad') : String(err));
		} finally {
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="space-y-2.5 border-t border-border/60 px-4 py-3.5">
	<p class="text-xs leading-relaxed text-muted-foreground">{t('settings.scrobbling.keys_hint')}</p>
	<Button type="button" size="sm" variant="outline" onclick={() => api.openExternal(CREATE)}>
		{t('settings.scrobbling.keys_create')}
	</Button>
	<Input bind:value={key} placeholder="API key" aria-label="API key" autocomplete="off" spellcheck={false} />
	<Input bind:value={secret} type="password" placeholder="Shared secret" aria-label="Shared secret" autocomplete="off" />
	<Button type="submit" size="sm" disabled={saving || !key.trim() || !secret.trim()}>
		{t('settings.scrobbling.keys_save')}
	</Button>
</form>
