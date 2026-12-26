import { t, type TranslationKey } from '$lib/i18n.svelte';

/** The ones that reach outside the app (`lantun_plugin_api::RISKY`). */
const RISKY = ['network', 'files', 'links'];
export const risky = (permissions: string[]) => permissions.some((p) => RISKY.includes(p));
export const isRisky = (permission: string) => RISKY.includes(permission);

export const may = (permission: string) => t(`settings.plugins.may_${permission}` as TranslationKey);
/** One word, for a line that only names them. */
export const short = (permission: string) => t(`settings.plugins.short_${permission}` as TranslationKey);

/** What it is made of: code, a look, the sites it asks. */
export const uses = (p: { code: boolean; styles: boolean; hosts: string[] }) =>
	[
		p.code ? t('settings.plugins.uses_code') : '',
		p.styles ? t('settings.plugins.uses_css') : '',
		p.hosts.length ? t('settings.plugins.uses_web', { sites: p.hosts.join(', ') }) : ''
	]
		.filter(Boolean)
		.join(' · ');
