<script lang="ts">
	import { staggerOnce } from '$lib/motion/scrollreveal';
	// The Appearance tab. A miniature of the app beside the controls shows the result before the app
	// takes it.
	//
	// Performance is the reason for the shape. Every theme token lives on <html>, and a custom
	// property written there restyles the whole document: 160-200 ms on WebKitGTK (#217). The old
	// tint and roundness sliders and the colour picker wrote on every pointer move, so a drag queued
	// dozens of those and the slider itself stuttered. Now a drag only writes `draft`, which the
	// miniatures pick up as inline vars on themselves, and the app gets one write when the pointer
	// lets go (`onValueCommit`, ColorPicker's `onchange`). A click on a swatch or a palette is one
	// write too.
	import { onDestroy, untrack, type Snippet } from 'svelte';
	import { open } from '@tauri-apps/plugin-dialog';
	import { mode, setMode, userPrefersMode } from 'mode-watcher';
	import { fly } from 'svelte/transition';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		Cancel01Icon,
		Tick02Icon,
		Sun01Icon,
		Moon02Icon,
		ComputerIcon,
		PlusSignIcon,
		MinusSignIcon,
		ArrowTurnBackwardIcon
	} from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Switch } from '$lib/components/ui/switch';
	import { nameSwitches } from '$lib/motion/nameswitch';
	import { Slider } from '$lib/components/ui/slider';
	import { reveal } from '$lib/motion/themereveal';
	import * as Select from '$lib/components/ui/select';
	import * as Popover from '$lib/components/ui/popover';
	import ColorPicker from '$lib/components/shell/ColorPicker.svelte';
	import WallpaperSetting from './WallpaperSetting.svelte';
	import { MODES as KINETIC_MODES, STYLES } from '$lib/lyrics/kinetic/core';
	import Segmented from '../shell/Segmented.svelte';
	import { slideMark } from '$lib/motion/slidemark';
	import { LEVELS as ZOOM_LEVELS, setZoom, zoom } from '$lib/motion/zoom.svelte';
	import { playback, toast } from '$lib/player/player.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { linkSetMatchTheme } from '$lib/api';
	import { thumb } from '$lib/library/thumb';
	import { appIcon, chooseAppIcon } from '$lib/theme/appicon.svelte';
	import { t, type TranslationKey } from '$lib/i18n.svelte';
	import {
		THEMES,
		FONTS,
		theme,
		appearance,
		BACKDROPS,
		LYRIC_FX, LYRIC_ALIGNS,
		setAppearance,
		custom,
		effective,
		applyTheme,
		setCustom,
		syncMatugen,
		resetCustom,
		isDefaultCustom,
		readBack,
		familyName,
		fontAvailable,
		fileFonts,
		fileFamily,
		addFontFile,
		removeFontFile,
		registerFontFiles,
		onAccent,
		type Custom
	} from '$lib/theme/theme.svelte';

	// One component, five small tabs: they share the preview, the font state and the row shape.
	let { view }: { view: 'themes' | 'layout' | 'player' | 'stage' | 'motion' } = $props();


	const GROUP = 'mb-5 last:mb-1';
	const LABEL =
		'mb-2 px-1 text-[11px] font-semibold text-muted-foreground';
	const CARD = 'divide-y divide-border/60 overflow-hidden rounded-xl border bg-card';

	const isDark = $derived(mode.current === 'dark');

	// "System" while the system is already dark changes nothing to look at: no reveal for that.
	function pickMode(e: MouseEvent, id: Parameters<typeof setMode>[0]) {
		const dark = id === 'system' ? matchMedia('(prefers-color-scheme: dark)').matches : id === 'dark';
		if (dark === isDark) setMode(id);
		else reveal(e, () => setMode(id));
	}

	// --- Live preview -----------------------------------------------------------------------------
	// What a drag in progress would set. Empty between drags; the miniatures read it over `custom`.
	let draft = $state<{ accent?: string; hue?: number; radius?: number }>({});
	const live = $derived({
		accent: draft.accent ?? custom.accent,
		hue: draft.hue ?? custom.hue,
		radius: draft.radius ?? custom.radius,
		fontSans: custom.fontSans,
		fontHeading: custom.fontHeading
	});

	function commit(patch: Partial<Custom>) {
		clearTimeout(commitTimer); // a click (reset, a swatch) must not be undone by a pending slider commit
		setCustom(patch);
		for (const k of Object.keys(patch)) delete draft[k as keyof typeof draft];
	}

	// Sliders commit through a short debounce. A pointer drag commits once anyway, but bits-ui
	// commits on every arrow key, and a held key repeats at ~30 Hz.
	let commitTimer: ReturnType<typeof setTimeout> | undefined;
	function commitSoon(patch: Partial<Custom>) {
		clearTimeout(commitTimer);
		commitTimer = setTimeout(() => commit(patch), 150);
	}

	// --- Colours ----------------------------------------------------------------------------------
	// Picked to hold up as a fill under white text in both modes (all of them get the light
	// foreground from `onAccent`). Anything else is one click away in the custom picker.
	const ACCENTS = [
		'#e11d48',
		'#ea580c',
		'#d97706',
		'#16a34a',
		'#0d9488',
		'#2563eb',
		'#7c3aed',
		'#db2777'
	];
	const accentNow = $derived(live.accent?.toLowerCase() ?? null);
	const customAccent = $derived(accentNow && !ACCENTS.includes(accentNow) ? accentNow : null);
	// Matugen owns the palette and Mono stays monochrome, so accent picks have no effect under either.
	const accentLocked = $derived(appearance.matugen || theme.id === 'mono');
	let pickerOpen = $state(false);

	// Muted on purpose: the tint is a shade of grey, and a full-saturation rainbow under it promised
	// colours the setting never paints. Stops every 30 degrees, since oklch gradient interpolation
	// is too new to rely on in every webview this ships on.
	const TINT_TRACK = `linear-gradient(to right, ${Array.from(
		{ length: 13 },
		(_, i) => `oklch(0.72 0.1 ${i * 30})`
	).join(', ')})`;

	// --- Light / dark -----------------------------------------------------------------------------
	const MODES = $derived([
		{ id: 'light', label: t('settings.themes.mode_light'), icon: Sun01Icon },
		{ id: 'dark', label: t('settings.themes.mode_dark'), icon: Moon02Icon },
		{ id: 'system', label: t('settings.themes.mode_system'), icon: ComputerIcon }
	] as const);

	// --- Scale ------------------------------------------------------------------------------------
	const zoomIndex = $derived(Math.max(0, ZOOM_LEVELS.indexOf(zoom.level)));
	const pct = (level: number) => `${Math.round(level * 100)}%`;

	// --- Fonts ------------------------------------------------------------------------------------
	type FontKey = 'fontSans' | 'fontHeading';
	const FONT_ROWS: { key: FontKey; label: string; hint: string }[] = $derived([
		{
			key: 'fontSans',
			label: t('settings.themes.interface_font_label'),
			hint: t('settings.themes.interface_font_short_hint')
		},
		{
			key: 'fontHeading',
			label: t('settings.themes.heading_font_label'),
			hint: t('settings.themes.heading_font_short_hint')
		}
	]);
	/** Which entry in the font dropdown a resolved stack corresponds to. */
	const fontOptions = $derived([...FONTS, ...fileFonts()]);
	const matchFont = (stack: string) =>
		fontOptions.find((f) => familyName(f.value) === familyName(stack))?.value ?? 'custom';

	// Whether each font row is on "Custom", and the family name typed into it. Kept locally because
	// the select can sit on Custom before anything has been typed.
	let isCustomFont = $state<Record<FontKey, boolean>>({ fontSans: false, fontHeading: false });
	let fontName = $state<Record<FontKey, string>>({ fontSans: '', fontHeading: '' });

	// Once per mount, which is once per visit to the tab: the dialog unmounts its content on close.
	untrack(() => {
		readBack();
		// Catches a font deleted while the app was running, not just between launches.
		registerFontFiles();
		for (const key of ['fontSans', 'fontHeading'] as FontKey[]) {
			isCustomFont[key] = matchFont(effective[key]) === 'custom';
			fontName[key] = isCustomFont[key] ? familyName(effective[key]) : '';
		}
	});

	function chooseFont(key: FontKey, value: string) {
		isCustomFont[key] = value === 'custom';
		if (value === 'custom') fontName[key] = familyName(effective[key]);
		else setCustom({ [key]: value } as Partial<Custom>);
	}

	// Applying a font family rewrites --font-sans/--font-heading on <html>, which restyles and
	// reflows the whole app (and `apply` then re-reads the computed tokens). Doing that per
	// keystroke is what made typing a font name lag (#97), so the input updates immediately and the
	// theme follows once typing pauses. Half-typed names are meaningless anyway.
	const fontTimers: Record<FontKey, ReturnType<typeof setTimeout> | undefined> = {
		fontSans: undefined,
		fontHeading: undefined
	};

	onDestroy(() => {
		clearTimeout(commitTimer);
		clearTimeout(fontTimers.fontSans);
		clearTimeout(fontTimers.fontHeading);
	});

	function typeFont(key: FontKey, name: string) {
		fontName[key] = name;
		clearTimeout(fontTimers[key]);
		fontTimers[key] = setTimeout(() => {
			// Blank clears the override, so the preset's font comes back.
			setCustom({ [key]: name.trim() ? `'${name.trim()}', sans-serif` : null } as Partial<Custom>);
		}, 300);
	}

	async function pickFontFiles() {
		const picked = await open({
			multiple: true,
			title: t('settings.themes.load_font_dialog'),
			filters: [{ name: t('settings.themes.font_filter'), extensions: ['ttf', 'otf', 'woff', 'woff2'] }]
		});
		for (const path of picked ?? []) {
			try {
				toast.success(t('toasts.font_loaded', { name: await addFontFile(path) }));
			} catch (e) {
				toast.error(String(e));
			}
		}
	}

	// --- App icon ---------------------------------------------------------------------------------
	async function pickAppIcon() {
		try {
			const picked = await open({
				title: t('settings.themes.app_icon_dialog'),
				filters: [{ name: t('settings.themes.app_icon_filter'), extensions: ['png'] }]
			});
			if (typeof picked !== 'string') return;
			await chooseAppIcon(picked);
			toast.success(t('toasts.app_icon_set'));
		} catch (e) {
			toast.error(String(e));
		}
	}

	async function resetAppIcon() {
		try {
			await chooseAppIcon(null);
		} catch (e) {
			toast.error(String(e));
		}
	}

	function resetAll() {
		clearTimeout(commitTimer);
		clearTimeout(fontTimers.fontSans);
		clearTimeout(fontTimers.fontHeading);
		resetCustom();
		draft = {};
		isCustomFont = { fontSans: false, fontHeading: false };
		fontName = { fontSans: '', fontHeading: '' };
	}
	import { SCENE_IDS } from '$lib/rain/scenes';
	import { CREDITS, isPlace, PLACES } from '$lib/rain/rainplaces';
	import { OWN_MAX, saveOwnVideo } from '$lib/rain/ownvideo';
	const SCENE_SLIDERS = ['sceneIntensity', 'sceneSpeed', 'sceneSize'] as const;
	type SceneLabel =
		| (typeof SCENE_SLIDERS)[number]
		| `rain_${'view' | 'photo' | 'video' | 'fill' | 'resolution' | 'fps' | 'everywhere' | 'volume'}`
		| 'rainFall'
		| 'rainLightning'
		| 'rainClock'
		| 'rainAuto';

	// The places are filmed at night; only a still picture takes its colour from the hour.
	const rainMain = $derived<('rainFall' | 'rainClock')[]>(appearance.rainView === 'cover' || appearance.rainView === 'photo' ? ['rainFall', 'rainClock'] : ['rainFall']);
	// Lightning only goes with rain.
	const rainSwitches = $derived<('rainLightning' | 'rainAuto')[]>(appearance.rainFall ? ['rainLightning', 'rainAuto'] : ['rainAuto']);
	let photoInput: HTMLInputElement | undefined = $state();
	let videoInput: HTMLInputElement | undefined = $state();
	async function pickVideo(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		try {
			if (!file.type.startsWith('video/') || file.size > OWN_MAX) throw new Error('unusable');
			// One that can't be played here would only leave a black window.
			const url = URL.createObjectURL(file);
			const probe = Object.assign(document.createElement('video'), { src: url, muted: true, preload: 'auto' });
			await new Promise((done, failed) => ((probe.onloadeddata = done), (probe.onerror = failed))).finally(() => {
				probe.pause();
				probe.removeAttribute('src');
				probe.load();
				URL.revokeObjectURL(url);
			});
			await saveOwnVideo(file);
			window.dispatchEvent(new Event('rain-photo'));
		} catch {
			toast(t('settings.themes.rain_video_failed'));
		}
	}
	/** The photo is kept small enough for local storage, cut to the window's shape. */
	async function pickPhoto(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		try {
			const img = await createImageBitmap(file);
			try {
				const out = Object.assign(document.createElement('canvas'), { width: 1600, height: 900 });
				const k = Math.max(out.width / img.width, out.height / img.height);
				out.getContext('2d')!.drawImage(img, (out.width - img.width * k) / 2, (out.height - img.height * k) / 2, img.width * k, img.height * k);
				localStorage.setItem('rain_photo', out.toDataURL('image/jpeg', 0.82));
				window.dispatchEvent(new Event('rain-photo'));
			} finally {
				img.close();
			}
		} catch {
			toast(t('settings.themes.rain_photo_failed'));
		}
	}
</script>

<!-- Same row as the Discord tab: the description runs the full width under the title and control,
     because this column shares the dialog with the preview. -->
{#snippet row(o: {
	title: string;
	desc?: string;
	badge?: string;
	control?: Snippet;
	below?: Snippet;
})}
	<div data-setting-row class="px-4 py-3.5">
		<div class="flex min-h-8 items-center justify-between gap-4">
			<div class="flex min-w-0 items-center gap-2">
				<span data-row-title class="text-sm font-medium">{o.title}</span>
				{#if o.badge}
					<span
						class="rounded-full bg-primary/12 px-1.5 py-0.5 text-[10px] font-semibold text-foreground"
					>
						{o.badge}
					</span>
				{/if}
			</div>
			{#if o.control}
				<div class="shrink-0" {@attach nameSwitches}>{@render o.control()}</div>
			{/if}
		</div>
		{#if o.desc}
			<p class="mt-1 max-w-prose text-xs leading-relaxed text-muted-foreground">{o.desc}</p>
		{/if}
		{#if o.below}
			<div class="mt-3">{@render o.below()}</div>
		{/if}
	</div>
{/snippet}

<!-- A small reset beside a control that has been moved off the theme's value. Kept in the layout
     (invisible) when there is nothing to reset, so the row does not shift when it appears. -->
{#snippet resetIcon(on: boolean, onclick: () => void)}
	<Button
		variant="ghost"
		size="icon-sm"
		class="text-muted-foreground {on ? '' : 'invisible'}"
		aria-label={t('common.reset')}
		title={t('common.reset')}
		{onclick}
	>
		<HugeiconsIcon icon={ArrowTurnBackwardIcon} size={15} strokeWidth={2} />
	</Button>
{/snippet}

<!-- Options scroll, the preview does not. Side by side from `lg` up; below it the preview becomes a
     strip above the options, since under the options it would be out of sight while dragging. -->
<div class="flex min-h-0 flex-1 max-lg:flex-col-reverse">
	<!-- relative: see the content pane in SettingsDialog (#406). -->
	<div use:staggerOnce class="relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden px-6 py-4">
		{#if view === 'themes'}
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.theme')}</h3>
			<div data-settings-card class={CARD}>
				<!-- Chips, not miniatures: the preview beside this column already shows the chosen
				     palette in full. Each swatch carries the palette's own classes, so it is the
				     preset's background and accent whatever is applied on top. -->
				<div use:slideMark class="flex flex-wrap gap-2 p-4 [--mark-bg:color-mix(in_oklab,var(--primary)_10%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]" role="group" aria-label={t('a11y.theme')}>
					{#each THEMES as th (th.id)}
						<button
							type="button"
							onclick={(e) => {
								if (th.id === theme.id) return;
								if (th.id === 'mono') pickerOpen = false;
								reveal(e, () => applyTheme(th.id));
							}}
							aria-pressed={theme.id === th.id}
							class="flex cursor-pointer items-center gap-2 rounded-full border py-1.5 pr-3.5 pl-2 text-sm transition-colors {theme.id ===
							th.id
								? 'border-transparent font-medium'
								: 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
						>
							<span
								class="theme-{th.id} {isDark
									? 'dark'
									: ''} size-4 shrink-0 rounded-full bg-[linear-gradient(135deg,var(--background)_50%,var(--primary)_50%)] ring-1 ring-foreground/20"
							></span>
							{th.label}
						</button>
					{/each}
				</div>
				{@render row({
					title: t('settings.themes.mode'),
					desc: t('settings.themes.mode_hint'),
					below: modePicker
				})}
				{#if link.status !== 'off'}
					{@render row({
						title: t('settings.themes.match'),
						desc: t('settings.themes.match_hint'),
						control: matchSwitch
					})}
				{/if}
			</div>
		</section>

		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.colors')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({
					title: t('settings.themes.primary_color'),
					desc: t('settings.themes.accent_hint'),
					below: accentSwatches
				})}
				{#if theme.id === 'default' || theme.id === 'material'}
					{@render row({
						title: t('settings.themes.background_color'),
						desc: t('settings.themes.tint_hint'),
						control: tintReset,
						below: tintSlider
					})}
				{:else}
					{@render row({
						title: t('settings.themes.background_color'),
						desc: t('settings.themes.tint_palette_hint', {
							theme: THEMES.find((x) => x.id === theme.id)?.label ?? ''
						})
					})}
				{/if}
				{@render row({
					title: t('settings.themes.artwork_accent'),
					badge: t('settings.themes.experimental'),
					desc: t('settings.themes.artwork_accent_hint'),
					control: artworkAccentSwitch
				})}
				{@render row({
					title: t('settings.themes.matugen'),
					desc: t('settings.themes.matugen_hint'),
					control: matugenSwitch
				})}
				{@render resetRow()}
			</div>
		</section>

		{:else if view === 'layout'}
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.interface')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({
					title: t('settings.themes.roundness'),
					desc: t('settings.themes.roundness_hint'),
					control: radiusValue,
					below: radiusSlider
				})}
				{@render row({
					title: t('settings.themes.zoom'),
					desc: t('settings.themes.zoom_hint'),
					control: zoomStepper
				})}
				{@render row({
					title: t('settings.themes.app_icon'),
					desc: t('settings.themes.app_icon_hint'),
					control: appIconButtons
				})}
				{@render row({
					title: t('settings.themes.blur_playlist_header'),
					desc: t('settings.themes.blur_playlist_header_hint'),
					control: blurHeaderSwitch
				})}
				{@render row({
					title: t('settings.themes.now_playing_pill'),
					desc: t('settings.themes.now_playing_pill_hint'),
					control: nowPlayingPillSwitch
				})}
			</div>
		</section>

		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.typography')}</h3>
			<div data-settings-card class={CARD}>
				{#each FONT_ROWS as fr (fr.key)}
					<!-- Zero-arg wrappers: a snippet passed as a value can't carry arguments. -->
					{#snippet pick()}{@render fontSelect(fr.key, fr.label)}{/snippet}
					{#snippet type()}{@render fontInput(fr.key, fr.label)}{/snippet}
					{@render row({
						title: fr.label,
						desc: fr.hint,
						control: pick,
						below: isCustomFont[fr.key] ? type : undefined
					})}
				{/each}
				{@render row({
					title: t('settings.themes.lyric_font'),
					desc: t('settings.themes.lyric_font_hint'),
					below: lyricFontPicker
				})}
				{@render row({
					title: t('settings.themes.load_font_file'),
					desc: t('settings.themes.load_font_file_hint'),
					control: addFontButton,
					below: custom.fontFiles.length ? fontFileList : undefined
				})}
				{@render resetRow()}
			</div>
		</section>

		{:else if view === 'player'}
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.player_view')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({
					title: t('settings.themes.cover_lyric'),
					desc: t('settings.themes.cover_lyric_hint'),
					control: coverLyricSwitch
				})}
				{@render row({
					title: t('settings.themes.cover_lyric_romanized'),
					desc: t('settings.themes.cover_lyric_romanized_hint'),
					control: coverLyricRomanizedSwitch
				})}
				{@render row({
					title: t('settings.themes.player_album'),
					desc: t('settings.themes.player_album_hint'),
					control: playerAlbumSwitch
				})}
				{@render row({
					title: t('settings.themes.open_player'),
					desc: t('settings.themes.open_player_hint'),
					control: openPlayerSwitch
				})}
				{@render row({
					title: t('settings.themes.vinyl'),
					desc: t('settings.themes.vinyl_hint'),
					control: vinylSwitch
				})}
				{@render row({
					title: t('settings.themes.lyric_align'),
					desc: t('settings.themes.lyric_align_hint'),
					below: lyricAlignPicker
				})}
				{@render row({
					title: t('settings.themes.lyric_fx'),
					desc: t('settings.themes.lyric_fx_hint'),
					below: lyricFxPicker
				})}
				<details class="group/adv">
<summary class="cursor-pointer px-4 py-3 text-sm font-medium text-muted-foreground marker:content-[''] after:float-right after:content-['+'] group-open/adv:after:content-['-']">{t('settings.themes.advanced')}</summary>
<div class="divide-y divide-border/60 border-t border-border/60">
				{@render row({
					title: t('settings.themes.popup_light'),
					desc: t('settings.themes.popup_light_hint'),
					control: popupLightSwitch
				})}
				{@render row({
					title: t('settings.themes.glass'),
					desc: t('settings.themes.glass_hint'),
					control: glassSwitch
				})}
</div>
</details>
			</div>
		</section>

		{:else if view === 'stage'}
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.background')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({
					title: t('settings.themes.artwork_background'),
					desc: t('settings.themes.artwork_background_hint'),
					control: artworkBgSwitch
				})}
				{@render row({
					title: t('settings.themes.vivid_background'),
					desc: t('settings.themes.vivid_background_hint'),
					control: vividBgSwitch
				})}
				{@render row({
					title: t('settings.themes.moving_background'),
					desc: t('settings.themes.moving_background_hint'),
					control: livingBgSwitch
				})}
				{@render row({
					title: t('settings.themes.backdrop'),
					desc: t('settings.themes.backdrop_hint'),
					below: backdropPicker
				})}
			</div>
		</section>
		<section class={GROUP}>
			<h3 class={LABEL}>{t('kinetic.group_title')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({ title: t('kinetic.toggle'), desc: t('kinetic.toggle_hint'), control: kineticSwitch })}
				<!-- The wallpaper shows kinetic lyrics too, so either one brings out the choices. -->
				{#if appearance.theaterKinetic || appearance.wallpaper}
					{@render row({ title: t('kinetic.style_label'), desc: t('kinetic.style_hint'), control: kineticStyleSelect })}
					{@render row({ title: t('kinetic.mode_label'), desc: t('kinetic.mode_hint'), control: kineticModeSelect })}
					{@render row({ title: t('kinetic.own_background'), desc: t('kinetic.own_background_hint'), control: kineticOwnSwitch })}
					{#if appearance.kineticOwnBackground}
						{@render row({ title: t('kinetic.live'), desc: t('kinetic.live_hint'), control: kineticLiveSwitch })}
					{/if}
					{@render row({ title: t('kinetic.reactions'), desc: t('kinetic.reactions_hint'), control: kineticReactSwitch })}
					{@render row({ title: t('kinetic.wide_label'), desc: t('kinetic.wide_hint'), below: kineticWideSlider })}
					{@render row({
						title: t('kinetic.color_label'),
						desc: t('kinetic.color_hint'),
						control: kineticColorSelect,
						below: appearance.kineticColor ? kineticColorPick : undefined
					})}
				{/if}
			</div>
		</section>
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.clock')}</h3>
			<div data-settings-card class={CARD}>
				{@render row({
					title: t('settings.themes.theater_clock'),
					desc: t('settings.themes.theater_clock_hint'),
					control: theaterClockSwitch
				})}
				{#if appearance.theaterClock}
					{@render row({
						title: t('settings.themes.theater_clock_side'),
						control: theaterClockSideSelect
					})}
					{@render row({
						title: t('settings.themes.theater_clock_format'),
						control: theaterClockFormatSelect
					})}
				{/if}
			</div>
		</section>
		<section class={GROUP}>
			<h3 class={LABEL}>{t('settings.sections.floating')}</h3>
			<div data-settings-card class={CARD}>
				<div class="px-4 py-3"><WallpaperSetting /></div>
			</div>
		</section>
		{:else}
			<section class={GROUP}>
				<div data-settings-card class={CARD}>
					{@render row({
					title: t('settings.themes.motion'),
					desc: t('settings.themes.motion_hint'),
					control: motionSelect
				})}
				{@render row({
					title: t('settings.themes.custom_cursor'),
					desc: t('settings.themes.custom_cursor_hint'),
					control: customCursorSwitch
				})}
					{@render row({
					title: t('settings.themes.theater_effects'),
					desc: t('settings.themes.theater_effects_hint'),
					control: theaterEffectsSwitch
				})}
					{@render row({
						title: t('settings.themes.living_cover'),
						desc: t('settings.themes.living_cover_hint'),
						control: livingCoverSwitch
					})}
<details class="group/adv">
<summary class="cursor-pointer px-4 py-3 text-sm font-medium text-muted-foreground marker:content-[''] after:float-right after:content-['+'] group-open/adv:after:content-['-']">{t('settings.themes.advanced')}</summary>
<div class="divide-y divide-border/60 border-t border-border/60">
				{@render row({
					title: t('settings.themes.smooth_frames'),
					desc: t('settings.themes.smooth_frames_hint'),
					control: smoothFramesSwitch
				})}
</div>
</details>
				</div>
			</section>
		{/if}
	</div>

</div>

{#snippet resetRow()}
	{@render row({
		title: t('common.reset'),
		desc: t('settings.themes.reset_theme_hint'),
		control: resetButton
	})}
{/snippet}

{#snippet resetButton()}
	<Button variant="outline" size="sm" disabled={isDefaultCustom()} onclick={resetAll}>
		<HugeiconsIcon icon={ArrowTurnBackwardIcon} size={15} strokeWidth={2} />
		{t('common.reset')}
	</Button>
{/snippet}

<!-- Segmented, like audio quality: one exclusive choice. Under the description rather than beside
     the title, so a wide font or a long translation doesn't squeeze the title onto two lines. -->
{#snippet modePicker()}
	<div use:slideMark class="seg inline-flex rounded-full bg-muted p-0.5 [--mark-bg:var(--background)] [--mark-shadow:0_1px_4px_rgb(0_0_0/0.25)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_16%,transparent)]">
		{#each MODES as m (m.id)}
			<button
				type="button"
				onclick={(e) => pickMode(e, m.id)}
				aria-pressed={userPrefersMode.current === m.id}
				class="flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium transition-colors {userPrefersMode.current ===
				m.id
					? 'text-foreground'
					: 'text-muted-foreground hover:text-foreground'}"
			>
				<HugeiconsIcon icon={m.icon} size={14} strokeWidth={2} />
				{m.label}
			</button>
		{/each}
	</div>
{/snippet}

{#snippet accentSwatches()}
	<div class="flex flex-wrap items-center gap-2">
		<!-- The palette's own accent: the swatch carries the palette's classes and reads --primary
		     there, so it shows the preset's colour even while a custom one is applied. -->
		<button
			type="button"
			disabled={accentLocked}
			onclick={(e) => reveal(e, () => commit({ accent: null }))}
			aria-pressed={!accentNow}
			aria-label={t('settings.themes.accent_theme')}
			title={t('settings.themes.accent_theme')}
			class="theme-{theme.id} {isDark
				? 'dark'
				: ''} flex size-7 cursor-pointer items-center justify-center rounded-full bg-primary text-primary-foreground ring-offset-2 ring-offset-card disabled:cursor-default disabled:opacity-40 {accentNow
				? ''
				: 'ring-2 ring-foreground/60'}"
		>
			{#if !accentNow}
				<HugeiconsIcon icon={Tick02Icon} size={14} strokeWidth={2.6} />
			{/if}
		</button>
		<span class="mx-0.5 h-5 w-px bg-border"></span>
		{#each ACCENTS as hex (hex)}
			<button
				type="button"
				disabled={accentLocked}
				onclick={(e) => reveal(e, () => commit({ accent: hex }))}
				aria-pressed={accentNow === hex}
				aria-label="{t('a11y.choose_accent')}: {hex}"
				title={hex}
				class="flex size-7 cursor-pointer items-center justify-center rounded-full ring-offset-2 ring-offset-card disabled:cursor-default disabled:opacity-40 {accentNow ===
				hex
					? 'ring-2 ring-foreground/60'
					: ''}"
				style="background:{hex}; color:{onAccent(hex)}"
			>
				{#if accentNow === hex}
					<HugeiconsIcon icon={Tick02Icon} size={14} strokeWidth={2.6} />
				{/if}
			</button>
		{/each}
		<Popover.Root
			bind:open={pickerOpen}
			onOpenChange={(o) => {
				if (o) readBack();
				else draft.accent = undefined;
			}}
		>
			<!-- A hue wheel until a colour of your own is picked, then that colour. -->
			<Popover.Trigger
				disabled={accentLocked}
				aria-label={t('a11y.choose_accent')}
				title={t('a11y.choose_accent')}
				class="flex size-7 cursor-pointer items-center justify-center rounded-full ring-offset-2 ring-offset-card disabled:cursor-default disabled:opacity-40 {customAccent ||
				pickerOpen
					? 'ring-2 ring-foreground/60'
					: ''}"
				style={customAccent
					? `background:${customAccent}; color:${onAccent(customAccent)}`
					: 'background:conic-gradient(#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00); color:#fff'}
			>
				{#if customAccent}
					<HugeiconsIcon icon={Tick02Icon} size={14} strokeWidth={2.6} />
				{:else}
					<HugeiconsIcon icon={PlusSignIcon} size={14} strokeWidth={2.6} class="drop-shadow-sm" />
				{/if}
			</Popover.Trigger>
			<Popover.Content side="bottom" align="end" class="w-auto p-3">
				<ColorPicker
					value={custom.accent ?? effective.accent}
					oninput={(hex) => (draft.accent = hex)}
					onchange={(hex) => commit({ accent: hex })}
				/>
			</Popover.Content>
		</Popover.Root>
	</div>
	{#if appearance.artworkAccent && !accentLocked && playback.now}
		<p class="mt-3 max-w-prose text-xs leading-relaxed text-muted-foreground">
			{t('settings.themes.accent_artwork_note')}
		</p>
	{/if}
{/snippet}

{#snippet tintReset()}{@render resetIcon(custom.hue !== null, () => commit({ hue: null }))}{/snippet}

{#snippet tintSlider()}
	<Slider
		type="single"
		aria-label={t('a11y.background_tint')}
		max={360}
		step={1}
		value={draft.hue ?? effective.hue}
		onValueChange={(hue) => (draft.hue = hue)}
		onValueCommit={(hue) => commitSoon({ hue })}
		class="[&_[data-slot=slider-range]]:bg-transparent [&_[data-slot=slider-track]]:bg-(image:--tint-track)"
		style="--tint-track:{TINT_TRACK}"
	/>
{/snippet}

{#snippet radiusValue()}
	<div class="flex items-center gap-1">
		<span class="font-mono text-xs text-muted-foreground tabular-nums">
			{#key Math.round((draft.radius ?? effective.radius) * 16)}
				<span class="inline-block" in:fly={{ y: 6, duration: motionMs(180) }}>
					{Math.round((draft.radius ?? effective.radius) * 16)}px
				</span>
			{/key}
		</span>
		{@render resetIcon(custom.radius !== null, () => commit({ radius: null }))}
	</div>
{/snippet}

{#snippet radiusSlider()}
	<Slider
		type="single"
		aria-label={t('a11y.roundness')}
		max={1.5}
		step={0.05}
		value={draft.radius ?? effective.radius}
		onValueChange={(radius) => (draft.radius = radius)}
		onValueCommit={(radius) => commitSoon({ radius })}
	/>
{/snippet}

<!-- A stepper rather than a dropdown: the next size up or down is the usual change, and the middle
     shows where you are. Clicking the number goes back to 100%. -->
{#snippet zoomStepper()}
	<div class="flex items-center rounded-lg bg-muted p-0.5">
		<button
			type="button"
			onclick={() => setZoom(ZOOM_LEVELS[zoomIndex - 1])}
			disabled={zoomIndex === 0}
			aria-label={t('dialogs.shortcuts.zoom_out')}
			class="flex size-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
		>
			<HugeiconsIcon class="ico-drop" icon={MinusSignIcon} size={14} strokeWidth={2.2} />
		</button>
		<button
			type="button"
			onclick={() => setZoom(1)}
			aria-label="{t('a11y.zoom')}: {pct(zoom.level)}"
			title={t('dialogs.shortcuts.reset_zoom')}
			class="h-7 w-14 cursor-pointer rounded-md text-xs font-medium tabular-nums transition-colors hover:bg-background"
		>
			{#key zoom.level}<span class="inline-block" in:fly={{ y: 6, duration: motionMs(180) }}>{pct(zoom.level)}</span>{/key}
		</button>
		<button
			type="button"
			onclick={() => setZoom(ZOOM_LEVELS[zoomIndex + 1])}
			disabled={zoomIndex === ZOOM_LEVELS.length - 1}
			aria-label={t('dialogs.shortcuts.zoom_in')}
			class="flex size-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-background hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
		>
			<HugeiconsIcon icon={PlusSignIcon} size={14} strokeWidth={2.2} />
		</button>
	</div>
{/snippet}

{#snippet matchSwitch()}<Switch
		checked={link.matchTheme}
		onCheckedChange={(on) => {
			link.matchTheme = on;
			linkSetMatchTheme(on).catch((e) => toast.error(String(e)));
		}}
	/>{/snippet}
{#snippet artworkAccentSwitch()}<Switch
		checked={appearance.artworkAccent}
		disabled={accentLocked}
		onCheckedChange={(on) => setAppearance({ artworkAccent: on })}
	/>{/snippet}
{#snippet matugenSwitch()}<Switch
		checked={appearance.matugen}
		onCheckedChange={async (on) => {
			pickerOpen = false;
			setAppearance({ matugen: on });
			await syncMatugen();
		}}
	/>{/snippet}
{#snippet blurHeaderSwitch()}<Switch
		checked={appearance.blurPlaylistHeader}
		onCheckedChange={(on) => setAppearance({ blurPlaylistHeader: on })}
	/>{/snippet}
{#snippet nowPlayingPillSwitch()}<Switch
		checked={appearance.nowPlayingPill}
		onCheckedChange={(on) => setAppearance({ nowPlayingPill: on })}
	/>{/snippet}
{#snippet theaterEffectsSwitch()}<Switch
		checked={appearance.theaterEffects}
		onCheckedChange={(on) => setAppearance({ theaterEffects: on })}
	/>{/snippet}
{#snippet livingCoverSwitch()}<Switch
		checked={appearance.livingCover}
		onCheckedChange={(on) => setAppearance({ livingCover: on })}
	/>{/snippet}
{#snippet theaterClockSwitch()}<Switch
		checked={appearance.theaterClock}
		onCheckedChange={(on) => setAppearance({ theaterClock: on })}
	/>{/snippet}

{#snippet smoothFramesSwitch()}<Switch
		checked={appearance.smoothFrames}
		onCheckedChange={(on) => setAppearance({ smoothFrames: on })}
	/>{/snippet}
{#snippet customCursorSwitch()}<Switch
		checked={appearance.customCursor}
		onCheckedChange={(on) => setAppearance({ customCursor: on })}
	/>{/snippet}
{#snippet motionSelect()}
	<Segmented
		label={t('settings.themes.motion')}
		value={appearance.motion}
		options={(['full', 'calm', 'off'] as const).map((v) => ({ value: v, label: t(`settings.themes.motion_${v}`) }))}
		onpick={(motion) => setAppearance({ motion })}
	/>
{/snippet}

{#snippet theaterClockSideSelect()}
	<Segmented
		label={t('settings.themes.theater_clock_side')}
		value={appearance.theaterClockSide}
		options={(['left', 'right'] as const).map((v) => ({ value: v, label: t(`settings.themes.theater_clock_${v}`) }))}
		onpick={(theaterClockSide) => setAppearance({ theaterClockSide })}
	/>
{/snippet}

{#snippet theaterClockFormatSelect()}
	<Segmented
		label={t('settings.themes.theater_clock_format')}
		value={appearance.theaterClockFormat}
		options={(['auto', '12', '24'] as const).map((v) => ({ value: v, label: t(`settings.themes.theater_clock_format_${v}`) }))}
		onpick={(theaterClockFormat) => setAppearance({ theaterClockFormat })}
	/>
{/snippet}

{#snippet coverLyricSwitch()}<Switch
		checked={appearance.coverLyric}
		onCheckedChange={(on) => setAppearance({ coverLyric: on })}
	/>{/snippet}
{#snippet kineticSwitch()}<Switch
		checked={appearance.theaterKinetic}
		onCheckedChange={(theaterKinetic) => setAppearance({ theaterKinetic })}
	/>{/snippet}
{#snippet kineticLiveSwitch()}<Switch
		checked={appearance.kineticLive}
		onCheckedChange={(kineticLive) => setAppearance({ kineticLive })}
	/>{/snippet}
{#snippet kineticReactSwitch()}<Switch
		checked={appearance.kineticReactions}
		onCheckedChange={(kineticReactions) => setAppearance({ kineticReactions })}
	/>{/snippet}
{#snippet kineticOwnSwitch()}<Switch
		checked={appearance.kineticOwnBackground}
		onCheckedChange={(kineticOwnBackground) => setAppearance({ kineticOwnBackground })}
	/>{/snippet}
{#snippet kineticWideSlider()}<div class="mt-2">
		<Slider type="single" thumbLabel={t('kinetic.wide_label')} max={100} step={5} value={appearance.kineticWide}
			onValueChange={(kineticWide: number) => setAppearance({ kineticWide })} />
	</div>{/snippet}
{#snippet kineticColorSelect()}
	<Select.Root type="single" value={appearance.kineticColor ? 'own' : 'cover'}
		onValueChange={(v) => setAppearance({ kineticColor: v === 'own' ? appearance.kineticColor || '#e0487a' : '' })}>
		<Select.Trigger class="w-44" aria-label={t('kinetic.color_label')}>{t(appearance.kineticColor ? 'kinetic.color_own' : 'kinetic.color_cover')}</Select.Trigger>
		<Select.Content>
			<Select.Item value="cover" label={t('kinetic.color_cover')}>{t('kinetic.color_cover')}</Select.Item>
			<Select.Item value="own" label={t('kinetic.color_own')}>{t('kinetic.color_own')}</Select.Item>
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet kineticColorPick()}<div class="mt-3">
		<ColorPicker value={appearance.kineticColor} onchange={(kineticColor) => setAppearance({ kineticColor })} />
	</div>{/snippet}
{#snippet kineticStyleSelect()}
	<Select.Root type="single" value={appearance.kineticStyle} onValueChange={(v) => setAppearance({ kineticStyle: v as typeof appearance.kineticStyle })}>
		<Select.Trigger class="w-44" aria-label={t('kinetic.style_label')}>{t(`kinetic.${appearance.kineticStyle}`)}</Select.Trigger>
		<Select.Content>
			{#each STYLES as v (v)}
				<Select.Item value={v} label={t(`kinetic.${v}`)}>{t(`kinetic.${v}`)}</Select.Item>
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet kineticModeSelect()}
	<Select.Root type="single" value={appearance.kineticMode} onValueChange={(v) => setAppearance({ kineticMode: v as typeof appearance.kineticMode })}>
		<Select.Trigger class="w-44" aria-label={t('kinetic.mode_label')}>{t(`kinetic.${appearance.kineticMode}`)}</Select.Trigger>
		<Select.Content>
			{#each KINETIC_MODES as v (v)}
				<Select.Item value={v} label={t(`kinetic.${v}`)}>{t(`kinetic.${v}`)}</Select.Item>
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet coverLyricRomanizedSwitch()}<Switch
		checked={appearance.coverLyricRomanized}
		disabled={!appearance.coverLyric}
		onCheckedChange={(on) => setAppearance({ coverLyricRomanized: on })}
	/>{/snippet}
{#snippet playerAlbumSwitch()}<Switch
		checked={appearance.playerAlbum}
		onCheckedChange={(on) => setAppearance({ playerAlbum: on })}
	/>{/snippet}
{#snippet openPlayerSwitch()}<Switch
		checked={appearance.openPlayerOnPlay}
		onCheckedChange={(on) => setAppearance({ openPlayerOnPlay: on })}
	/>{/snippet}
{#snippet backdropPicker()}
	<div use:slideMark class="flex flex-wrap gap-1.5 [--mark-bg:var(--primary)]">
		{#each BACKDROPS as id (id)}
			<button
				type="button"
				onclick={() => setAppearance({ backdrop: id })}
				aria-pressed={appearance.backdrop === id}
				class="cursor-pointer rounded-full px-3 py-1.5 text-xs font-medium transition-colors {appearance.backdrop ===
				id
					? 'text-primary-foreground'
					: 'bg-foreground/[0.07] text-muted-foreground hover:text-foreground'}"
			>
				{t(`settings.themes.backdrop_${id}`)}
			</button>
		{/each}
	</div>
	{#if (SCENE_IDS as readonly string[]).includes(appearance.backdrop) || appearance.backdrop === 'rain'}
		<div class="mt-3 grid max-w-sm gap-2.5">
			{#if appearance.backdrop === 'rain'}
				{@render sceneRow('rain_view', rainView)}
				{#if appearance.rainView === 'photo'}{@render sceneRow('rain_photo', rainPhoto)}{/if}
				{#if appearance.rainView === 'video'}{@render sceneRow('rain_video', rainVideo)}{/if}
				{#if isPlace(appearance.rainView)}<p class="text-[11px] text-muted-foreground">{CREDITS[appearance.rainView]}</p>{/if}
				{#each rainMain as key (key)}
					{#snippet toggle()}<Switch
							checked={appearance[key]}
							aria-label={t(`settings.themes.${key}`)}
							onCheckedChange={(on) => setAppearance({ [key]: on })}
						/>{/snippet}
					{@render sceneRow(key, toggle)}
				{/each}
				{@render sceneRow('rain_everywhere', rainEverywhere)}
				{@render sceneRow('rain_resolution', rainResolution)}
				{@render sceneRow('rain_fps', rainFrames)}
				{#if appearance.rainFall}
					{@render sceneRow('rain_fill', rainFill)}
					{@render sceneRow('rain_volume', rainVolume)}
				{/if}
				{#each rainSwitches as key (key)}
					{#snippet toggle()}<Switch
							checked={appearance[key]}
							aria-label={t(`settings.themes.${key}`)}
							onCheckedChange={(on) => setAppearance({ [key]: on })}
						/>{/snippet}
					{@render sceneRow(key, toggle)}
				{/each}
			{/if}
			{#each appearance.backdrop === 'rain' && !appearance.rainFall ? [] : SCENE_SLIDERS as key (key)}
				{#snippet amount()}<Slider
						type="single"
						aria-label={t(`settings.themes.${key}`)}
						max={100}
						step={1}
						value={appearance[key]}
						onValueChange={(v) => setAppearance({ [key]: v })}
					/>{/snippet}
				{@render sceneRow(key, amount)}
			{/each}
		</div>
	{/if}
{/snippet}
{#snippet sceneRow(label: SceneLabel, control: Snippet)}
	<div class="flex min-h-7 items-center gap-3 text-xs text-muted-foreground">
		<span class="w-28 shrink-0">{t(`settings.themes.${label}`)}</span>
		<div class="flex min-w-0 flex-1 items-center">{@render control()}</div>
	</div>
{/snippet}
{#snippet rainView()}
	<Select.Root type="single" value={appearance.rainView} onValueChange={(v) => setAppearance({ rainView: v as typeof appearance.rainView })}>
		<Select.Trigger class="w-full" aria-label={t('settings.themes.rain_view')}>
			{t(`settings.themes.rain_view_${appearance.rainView}`)}
		</Select.Trigger>
		<Select.Content>
			{#each [...PLACES, 'video', 'cover', 'photo'] as const as v (v)}
				<Select.Item value={v} label={t(`settings.themes.rain_view_${v}`)}>{t(`settings.themes.rain_view_${v}`)}</Select.Item>
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet rainPhoto()}
	<input bind:this={photoInput} type="file" accept="image/*" class="hidden" onchange={pickPhoto} />
	<Button variant="secondary" size="sm" onclick={() => photoInput?.click()}>{t('settings.themes.rain_pick')}</Button>
{/snippet}
{#snippet rainVideo()}
	<input bind:this={videoInput} type="file" accept="video/*" class="hidden" onchange={pickVideo} />
	<Button variant="secondary" size="sm" onclick={() => videoInput?.click()}>{t('settings.themes.rain_video_pick')}</Button>
{/snippet}
{#snippet rainFill()}
	<div class="flex min-w-0 flex-1 items-center gap-2">
		<Select.Root type="single" value={appearance.rainFill} onValueChange={(v) => setAppearance({ rainFill: v as typeof appearance.rainFill })}>
			<Select.Trigger class="min-w-0 flex-1" aria-label={t('settings.themes.rain_fill')}>
				{t(`settings.themes.rain_fill_${appearance.rainFill}`)}
			</Select.Trigger>
			<Select.Content>
				{#each ['puddle', 'half', 'full'] as const as v (v)}
					<Select.Item value={v} label={t(`settings.themes.rain_fill_${v}`)}>{t(`settings.themes.rain_fill_${v}`)}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
		<Button variant="secondary" size="sm" onclick={() => window.dispatchEvent(new Event('rain-drain'))}>{t('settings.themes.rain_drain')}</Button>
	</div>
{/snippet}
{#snippet rainResolution()}
	<Select.Root
		type="single"
		value={String(appearance.rainHeight)}
		onValueChange={(v) => setAppearance({ rainHeight: +v as typeof appearance.rainHeight })}
	>
		<Select.Trigger class="w-full" aria-label={t('settings.themes.rain_resolution')}>
			{appearance.rainHeight ? `${appearance.rainHeight}p` : t('settings.themes.rain_native')}
		</Select.Trigger>
		<Select.Content>
			<Select.Item value="0" label={t('settings.themes.rain_native')}>{t('settings.themes.rain_native')}</Select.Item>
			{#each [720, 1080, 1440, 2160] as p (p)}<Select.Item value={String(p)} label="{p}p">{p}p</Select.Item>{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet rainFrames()}
	<Select.Root type="single" value={String(appearance.rainFps)} onValueChange={(v) => setAppearance({ rainFps: +v as 30 | 60 })}>
		<Select.Trigger class="w-full" aria-label={t('settings.themes.rain_fps')}>{appearance.rainFps} fps</Select.Trigger>
		<Select.Content>
			{#each [30, 60] as f (f)}<Select.Item value={String(f)} label="{f} fps">{f} fps</Select.Item>{/each}
		</Select.Content>
	</Select.Root>
{/snippet}
{#snippet rainEverywhere()}<Switch
		checked={appearance.rainEverywhere}
		aria-label={t('settings.themes.rain_everywhere')}
		onCheckedChange={(on) => setAppearance({ rainEverywhere: on })}
	/>{/snippet}
{#snippet rainVolume()}<Slider
		type="single"
		aria-label={t('settings.themes.rain_volume')}
		max={100}
		step={1}
		value={appearance.rainVolume}
		onValueChange={(v) => setAppearance({ rainVolume: v })}
	/>{/snippet}
{#snippet lyricFontPicker()}
	<div use:slideMark class="flex flex-wrap gap-1.5 [--mark-bg:var(--primary)]">
		{#each [{ label: t('settings.themes.lyric_font_theme'), value: '' }, ...fontOptions] as f (f.label)}
			<button
				type="button"
				onclick={() => setAppearance({ lyricFont: f.value })}
				aria-pressed={appearance.lyricFont === f.value}
				style:font-family={f.value || null}
				class="cursor-pointer rounded-full px-3 py-1.5 text-sm transition-colors {appearance.lyricFont === f.value
					? 'text-primary-foreground'
					: 'bg-foreground/[0.07] text-muted-foreground hover:text-foreground'}"
			>
				{f.label}
			</button>
		{/each}
	</div>
{/snippet}
{#snippet lyricAlignPicker()}
	<div use:slideMark class="flex flex-wrap gap-1.5 [--mark-bg:var(--primary)]">
		{#each LYRIC_ALIGNS as id (id)}
			<button
				type="button"
				onclick={() => setAppearance({ lyricAlign: id })}
				aria-pressed={appearance.lyricAlign === id}
				class="cursor-pointer rounded-full px-3 py-1.5 text-xs font-medium transition-colors {appearance.lyricAlign === id
					? 'text-primary-foreground'
					: 'bg-foreground/[0.07] text-muted-foreground hover:text-foreground'}"
			>
				{t(`settings.themes.lyric_align_${id}`)}
			</button>
		{/each}
	</div>
{/snippet}
{#snippet lyricFxPicker()}
	<div use:slideMark class="flex flex-wrap gap-1.5 [--mark-bg:var(--primary)]">
		{#each LYRIC_FX as id (id)}
			<button
				type="button"
				onclick={() => setAppearance({ lyricFx: id })}
				aria-pressed={appearance.lyricFx === id}
				class="cursor-pointer rounded-full px-3 py-1.5 text-xs font-medium transition-colors {appearance.lyricFx === id
					? 'text-primary-foreground'
					: 'bg-foreground/[0.07] text-muted-foreground hover:text-foreground'}"
			>
				{t(`settings.themes.lyric_fx_${id}`)}
			</button>
		{/each}
	</div>
{/snippet}
{#snippet popupLightSwitch()}<Switch
		checked={appearance.popupLight}
		onCheckedChange={(on) => setAppearance({ popupLight: on })}
	/>{/snippet}
{#snippet glassSwitch()}<Switch
		checked={appearance.glass}
		onCheckedChange={(on) => setAppearance({ glass: on })}
	/>{/snippet}
{#snippet vinylSwitch()}<Switch
		checked={appearance.vinyl}
		onCheckedChange={(on) => setAppearance({ vinyl: on })}
	/>{/snippet}
{#snippet artworkBgSwitch()}<Switch
		checked={appearance.artworkBackground}
		onCheckedChange={(on) => setAppearance({ artworkBackground: on })}
	/>{/snippet}
{#snippet livingBgSwitch()}<Switch
		checked={appearance.livingBackground}
		disabled={!appearance.artworkBackground}
		onCheckedChange={(on) => setAppearance({ livingBackground: on })}
	/>{/snippet}
{#snippet vividBgSwitch()}<Switch
		checked={appearance.vividBackground}
		disabled={!appearance.artworkBackground}
		onCheckedChange={(on) => setAppearance({ vividBackground: on })}
	/>{/snippet}
{#snippet fontSelect(key: FontKey, label: string)}
	<Select.Root
		type="single"
		value={isCustomFont[key] ? 'custom' : matchFont(effective[key])}
		onValueChange={(v) => chooseFont(key, v)}
	>
		<Select.Trigger class="w-44 shrink-0" aria-label={label}>
			<span class="min-w-0 flex-1 truncate text-left" style="font-family:{effective[key]}">
				{isCustomFont[key] ? t('common.custom') : familyName(effective[key])}
			</span>
		</Select.Trigger>
		<!-- max-w: a loaded font's name is whatever the file was called, and the dropdown grows to
		     its widest item. -->
		<Select.Content class="max-w-64">
			{#each FONTS as f (f.value)}
				<Select.Item value={f.value} label={f.label}>
					<span class="block truncate" style="font-family:{f.value}">{f.label}</span>
				</Select.Item>
			{/each}
			{#if custom.fontFiles.length}
				<Select.Group>
					<Select.GroupHeading>{t('settings.themes.your_fonts')}</Select.GroupHeading>
					{#each fileFonts() as f (f.value)}
						<Select.Item value={f.value} label={f.label}>
							<span class="block truncate" style="font-family:{f.value}">{f.label}</span>
						</Select.Item>
					{/each}
				</Select.Group>
			{/if}
			<Select.Item value="custom" label={t('common.custom')}>{t('settings.themes.custom_font')}</Select.Item>
		</Select.Content>
	</Select.Root>
{/snippet}

{#snippet fontInput(key: FontKey, label: string)}
	<Input
		value={fontName[key]}
		oninput={(e) => typeFont(key, e.currentTarget.value)}
		placeholder={t('settings.themes.font_placeholder')}
		aria-label={t('settings.themes.font_aria', { label })}
		spellcheck={false}
		style="font-family:{effective[key]}"
	/>
	<!-- Probes the *applied* family, not the half-typed one: measuring a font on every keystroke is
	     the other half of #97, and a name mid-typing is never installed anyway. -->
	{#if fontName[key].trim() && !fontAvailable(familyName(effective[key]))}
		<p class="mt-1.5 text-xs text-muted-foreground">
			{t('settings.themes.font_not_installed')}
		</p>
	{/if}
{/snippet}

{#snippet addFontButton()}
	<Button variant="outline" size="sm" class="shrink-0" onclick={pickFontFiles}>{t('settings.themes.add_font')}</Button>
{/snippet}

{#snippet fontFileList()}
	<div class="flex flex-col gap-1.5">
		{#each custom.fontFiles as path (path)}
			<div class="flex items-center gap-3 rounded-lg bg-secondary/60 py-1.5 pr-1.5 pl-3 text-sm">
				<!-- The name is the identity; the path only earns a tooltip. A font called
				     BigBlueTerm437NerdFontMono-Regular is wider than the modal. -->
				<span class="min-w-0 flex-1 truncate" style="font-family:'{fileFamily(path)}'" title={path}>
					{fileFamily(path)}
				</span>
				<button
					type="button"
					onclick={() => removeFontFile(path)}
					aria-label={t('a11y.remove_font', { name: fileFamily(path) })}
					class="flex size-6 shrink-0 cursor-pointer items-center justify-center rounded text-muted-foreground transition-colors hover:bg-accent hover:text-accent-foreground"
				>
					<HugeiconsIcon class="ico-turn" icon={Cancel01Icon} size={14} />
				</button>
			</div>
		{/each}
	</div>
{/snippet}

{#snippet appIconButtons()}
	<div class="flex shrink-0 items-center gap-2">
		<img src={appIcon.src} alt="" class="size-7 rounded" />
		<Button variant="outline" size="sm" onclick={pickAppIcon}>{t('settings.themes.app_icon_pick')}</Button>
		<Button variant="ghost" size="sm" onclick={resetAppIcon}>{t('common.reset')}</Button>
	</div>
{/snippet}