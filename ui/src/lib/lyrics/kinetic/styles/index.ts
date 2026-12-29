// The kinetic styles by their setting names (`STYLES` in `../core.ts`), one file each.
import { screens } from './screens.ts';
import { dusk } from './dusk.ts';
import { collage } from './collage.ts';
import { rotor } from './rotor.ts';
import { reel } from './reel.ts';
import { paragraph } from './paragraph.ts';
import { pop } from './pop.ts';
import { page } from './page.ts';
import { handwriting } from './handwriting.ts';
import { editorial } from './editorial.ts';
import { sorot } from './sorot.ts';
import { bunga } from './bunga.ts';
import { strip } from './strip.ts';
import { cd } from './cd.ts';
import { tipo } from './tipo.ts';
import { bentuk } from './bentuk.ts';
import { sinema } from './sinema.ts';
import { retro } from './retro.ts';
import { gelombang } from './gelombang.ts';
import { lensa } from './lensa.ts';
import { ketik } from './ketik.ts';
import { brat } from './brat.ts';
import { blok, cetak, balon, angkasa } from './posters.ts';
import { denyut } from './denyut.ts';
import { gugus } from './gugus.ts';
import { SCENES_WEBGL } from '../../webgl/index.ts';

export type { Room, Scene } from './common.ts';

export const SCENES = {
	sorot,
	bunga,
	strip,
	cd,
	tipo,
	bentuk,
	sinema,
	retro,
	gelombang,
	lensa,
	ketik,
	brat,
	// The same, as a sticker: `brat.ts` reads which by the look's name.
	stiker: brat,
	blok,
	cetak,
	balon,
	angkasa,
	denyut,
	gugus,
	...SCENES_WEBGL,
	layar: screens,
	senja: dusk,
	kolase: collage,
	putar: rotor,
	roda: reel,
	paragraf: paragraph,
	pop,
	halaman: page,
	tulisan: handwriting,
	editorial
};
