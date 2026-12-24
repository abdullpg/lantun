// Rain, made rather than recorded: filtered noise for the steady hiss and the patter on the sill,
// and a low rumble for thunder. No audio files to ship.

export interface RainSound {
	level(gain: number): void;
	/** `delay` seconds after the flash, `near` 0..1: a far strike is later, duller and quieter. */
	thunder(delay?: number, near?: number): void;
	close(): void;
}

function noise(ctx: BaseAudioContext, seconds: number, drops: number): AudioBuffer {
	const buffer = ctx.createBuffer(2, ctx.sampleRate * seconds, ctx.sampleRate);
	for (let c = 0; c < 2; c++) {
		const data = buffer.getChannelData(c);
		if (!drops) for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
		else
			for (let d = 0; d < drops * seconds; d++) {
				// One drop: a click that dies in a few milliseconds.
				const at = Math.floor(Math.random() * (data.length - 600));
				const loud = Math.random() ** 3;
				for (let i = 0; i < 600; i++) data[at + i] += (Math.random() * 2 - 1) * loud * Math.exp(-i / 90);
			}
	}
	return buffer;
}

export function rainSound(ctx: BaseAudioContext): RainSound {
	const out = ctx.createGain();
	out.gain.value = 0;
	out.connect(ctx.destination);
	const play = (buffer: AudioBuffer, type: BiquadFilterType, hz: number, gain: number) => {
		const source = ctx.createBufferSource();
		source.buffer = buffer;
		source.loop = true;
		const filter = ctx.createBiquadFilter();
		filter.type = type;
		filter.frequency.value = hz;
		const volume = ctx.createGain();
		volume.gain.value = gain;
		source.connect(filter).connect(volume).connect(out);
		source.start();
	};
	play(noise(ctx, 4, 0), 'lowpass', 1400, 0.16);
	play(noise(ctx, 7, 140), 'highpass', 900, 0.55);
	const rumble = noise(ctx, 4, 0);
	return {
		level: (gain) => out.gain.setTargetAtTime(gain, ctx.currentTime, 0.25),
		thunder(delay = 0.9, near = 0.7) {
			const source = ctx.createBufferSource();
			source.buffer = rumble;
			const filter = ctx.createBiquadFilter();
			filter.type = 'lowpass';
			filter.frequency.value = 70 + near * 110;
			const volume = ctx.createGain();
			const t = ctx.currentTime + delay; // sound arrives after the light
			volume.gain.setValueAtTime(0, t);
			volume.gain.linearRampToValueAtTime(0.7 + near * 1.3, t + 0.35);
			volume.gain.exponentialRampToValueAtTime(0.001, t + 3.4);
			source.connect(filter).connect(volume).connect(out);
			source.start(t);
			source.stop(t + 3.6);
		},
		close: () => void (ctx as AudioContext).close?.()
	};
}
