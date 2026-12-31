# Third-party notices: karaoke

Limusic itself is GPL-3.0 ([LICENSE](LICENSE)). The karaoke feature (vocal removal) uses the
components below. The models, ONNX Runtime and DirectML are not part of the app’s executable or installer:
they are downloaded only when the user agrees, on every platform. The only files of this feature in the
Windows installer are the Microsoft Visual C++ runtime DLLs described at the end. Their
full licence and notice texts are stored with them: on Windows in `<app data dir>\runtime\onnxruntime-1.24.4\licenses\`,
on Linux/macOS next to the library in `<app data dir>/runtime/onnxruntime-1.24.4/`.

## UVR MDX-Net models (vocal removal)

- Three models from the same source, selectable in Settings → Karaoke: **UVR-MDX-NET-Inst_HQ_3**
  (Best), **UVR-MDX-NET-Inst_Main** (Balanced) and **UVR_MDXNET_3_9662** (Light).
- From [Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) by Anjok07 and
  aufr33. UVR is MIT-licensed; its README asks developers who use its models to "honor the MIT
  license by providing credit to UVR and its developers", which this notice, the download dialog
  and Settings → Karaoke do.
- Each model is downloaded from its official source, the `all_public_uvr_models` release of
  [TRvlvr/model_repo](https://github.com/TRvlvr/model_repo), only when the user asks for it, and
  checked against a pinned size and SHA-256 (`crates/karaoke/src/models.rs`).

## ONNX Runtime 1.24.4

- © Microsoft Corporation, MIT License. On Windows, `onnxruntime.dll` from the NuGet package
  `Microsoft.ML.OnnxRuntime.DirectML` 1.24.4, downloaded from the official NuGet feed (pinned size and SHA-256),
  unmodified. On Linux and macOS, downloaded on first use from the official Microsoft release archive
  (pinned size and SHA-256), extracting the unmodified shared library alongside its LICENSE, ThirdPartyNotices.txt,
  and Privacy.md. The [`ort`](https://github.com/pykeio/ort) crate (MIT OR Apache-2.0) is used only as
  the Rust binding.
- Licence and third-party notices: on Windows, `licenses\onnxruntime-LICENSE.txt` and
  `licenses\onnxruntime-ThirdPartyNotices.txt`. On Linux and macOS, stored as LICENSE and ThirdPartyNotices.txt
  in `<app data dir>/runtime/onnxruntime-1.24.4/`.

## Microsoft DirectML 1.15.4 (Windows)

- `DirectML.dll` from the NuGet package `Microsoft.AI.DirectML` 1.15.4, unmodified (pinned SHA-256),
  downloaded on the user's computer from the official NuGet feed at the user's request (only that one
  file is fetched from the package, using HTTP Range requests), under the Microsoft Software License
  Terms for DirectML (`licenses\DirectML-LICENSE.txt`, `licenses\DirectML-LICENSE-CODE.txt`,
  `licenses\DirectML-ThirdPartyNotices.txt`).
- Those terms state: "The software may collect information about you and your use of the software,
  and send that to Microsoft." DirectML is only loaded when karaoke runs on a graphics card; the
  download dialog says so.

## ONNX Runtime WebGPU execution provider (Linux)

- The package `onnxruntime-ep-webgpu` 0.5.0 (the same binary as NuGet `Microsoft.ML.OnnxRuntime.EP.WebGpu` 0.5.0), MIT license, downloaded on the user's computer from files.pythonhosted.org with a pinned size and SHA-256, unmodified.
- Loaded only when karaoke runs on the graphics card.

## Microsoft Visual C++ Redistributable (Windows)

- Limusic ships four Microsoft Visual C++ runtime DLLs in the Windows installer, in the `vcruntime` folder next to the app: vcruntime140.dll, vcruntime140_1.dll, msvcp140.dll and msvcp140_1.dll (under 1 MB in total, version 14.44 or newer), unmodified, copied from the Visual Studio redistributable folder that Microsoft's licence terms allow applications to redistribute. `onnxruntime.dll` needs them. They are only loaded when karaoke is turned on; the loader refuses a copy older than 14.44, and if the folder is missing it uses the system's copy instead (the Microsoft Visual C++ Redistributable 14.44 or newer), showing a message with Microsoft's download link when that is missing or older.

# Third-party notices: plugins

Built into the app (`crates/plugin-host`), unmodified, from crates.io:

- [wasmi](https://github.com/wasmi-labs/wasmi), MIT OR Apache-2.0: runs plugin code.
- [wasmprinter](https://github.com/bytecodealliance/wasm-tools), Apache-2.0 WITH LLVM-exception OR
  Apache-2.0 OR MIT: turns a plugin's module back into text for reading.
- [rust-cssparser](https://github.com/servo/rust-cssparser), MPL-2.0: reads plugin CSS.
- [ring](https://github.com/briansmith/ring), Apache-2.0 AND ISC: checks plugin signatures.
- [zip](https://github.com/zip-rs/zip2), MIT: reads plugin packages.

## Theme colours

- [material-color-utilities](https://github.com/material-foundation/material-color-utilities),
  Apache-2.0: picks the cover's colour and derives the Material 3 roles.

## Kinetic lyrics: fonts and paper

- [Sacramento](https://fonts.google.com/specimen/Sacramento), Anton, Abril Fatface, IM Fell English,
  Shrikhand and Mystery Quest, SIL Open Font License 1.1; Permanent Marker and Special Elite, Apache
  License 2.0. All from Google Fonts, with their licence texts in the same folder.
- [Young Serif](https://github.com/noirblancrouge/YoungSerif),
  [Familjen Grotesk](https://github.com/Familjen-Sthlm/Familjen-Grotesk),
  [Gochi Hand](https://fonts.google.com/specimen/Gochi+Hand) and
  [EB Garamond](https://github.com/octaviopardo/EBGaramond12),
  [Mynerve](https://github.com/carolinashort/MyNerve),
  [Archivo](https://github.com/Omnibus-Type/Archivo), SIL Open Font License 1.1. Licence texts
  are next to the files in `ui/static/fonts/`.
- Paper photographs Paper001, Paper005 and Paper006 from [ambientCG](https://ambientcg.com), CC0 1.0,
  resized and saved as WebP in `ui/static/kertas/`.

## Desk textures (`ui/static/bahan/`)

Photographs Bricks101, WoodFloor040 and Cork001 from [ambientCG](https://ambientcg.com), CC0 1.0,
saved as WebP.

The gallery's plaster and wet ground (`plester.webp`, `aspal.webp`) are
[White Plaster 02](https://polyhaven.com/a/white_plaster_02) and
[Asphalt 02](https://polyhaven.com/a/asphalt_02) from [Poly Haven](https://polyhaven.com), CC0 1.0,
resized to 512px and saved as WebP.

## Collage prints (`ui/static/kolase/`)

Plates from Wikimedia Commons, public domain by age. Cropped, and their paper lightened.

- `anemon.webp`, `lonceng.webp`: Pierre-Joseph Redouté (1759–1840), *Choix des plus belles fleurs*.
- `mawar.webp`: Pierre-Joseph Redouté, *Les Roses*.
- `burung.webp`: John James Audubon (1785–1851), *The Birds of America*.

## Kinetic lyrics: photographs (`ui/static/retro/`, `ui/static/bunga/`)

All CC0 1.0. Cropped, cut out from their grounds or darkened, and saved as WebP.

- `mesin-ketik`: [Paper Vintage](https://stocksnap.io/photo/paper-vintage-WRVYIIHEPY), it's me neosiam (StockSnap).
- `kaset`: [vintage cassette tape](https://www.rawpixel.com/image/5907587/photo-image-tape-public-domain-black) (rawpixel).
- `sampul`: [vintage vinyl record](https://www.rawpixel.com/image/6032521/photo-image-background-public-domain-vintage) (rawpixel).
- `televisi`: [old television set](https://www.rawpixel.com/image/3289583/free-photo-image-old-vintage-retro) (rawpixel).
- `piringan`: [Danchhi gramophone record](https://commons.wikimedia.org/wiki/File:Danchhi_gramophone_record.jpg) (Wikimedia Commons).
- `bunga/anggrek`: [White Orchid2](https://commons.wikimedia.org/wiki/File:White_Orchid2.jpg) (Wikimedia Commons).
- `bunga/kelopak-1` to `kelopak-3`: single petals cut out of the same orchid photograph.
- `bunga/aster`: [Fleabane With Black Background](https://commons.wikimedia.org/wiki/File:Fleabane_With_Black_Background.jpg) (Wikimedia Commons).

## Kinetic lyrics: small things (`ui/static/benda/`)

Photographs from Wikimedia Commons, all CC0 1.0, cut out from their grounds and saved as WebP.

- `bebek`: [Day 60 Just ducky](https://commons.wikimedia.org/wiki/File:Day_60_Just_ducky_(32363040674).jpg).
- `jepitan`: [Plastic clothespins](https://commons.wikimedia.org/wiki/File:Plastic_clothespins.jpg).
- `dadu`: [Dice, The Metropolitan Museum of Art 38.40.93](https://commons.wikimedia.org/wiki/File:Dice_MET_38.40.93(4).jpg).
- `kelereng`: [Several marbles](https://commons.wikimedia.org/wiki/File:Several_marbles.jpg).

## Kinetic lyrics: 3D emoji (`ui/static/emoji3d/`)

[Fluent Emoji](https://github.com/microsoft/fluentui-emoji) (`ui/static/emoji3d/`), MIT License, Copyright (c) Microsoft
Corporation. The 3D renders, saved as WebP.
