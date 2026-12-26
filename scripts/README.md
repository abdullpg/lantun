# Scripts

| Task | Windows (PowerShell) | Linux | macOS |
| --- | --- | --- | --- |
| Prepare the machine | `scripts\windows\setup.ps1` | `scripts/linux/setup.sh` | `scripts/macos/setup.sh` |
| Build | `scripts\windows\build.ps1` | `scripts/linux/build.sh` | `scripts/macos/build.sh` |
| Run every check | `scripts\windows\check.ps1` | `scripts/check.sh` | `scripts/check.sh` |

Run them from anywhere; they find the repository themselves.

The Linux and macOS setup and build scripts follow the CI steps but have not been run on a real
machine yet. The macOS build links Homebrew's libraries, so it only runs on the Mac that built it.

## Used by CI and releases

| File | What it does |
| --- | --- |
| `windows/check-imports.ps1` | Fails when the Windows exe gains a DLL it needs at startup. |
| `linux/fix-appdir-tls.sh` | Repairs the AppImage folder the bundler makes. |
| `linux/appdir-foreign-check.sh` | Checks that folder loads on other distros. |
| `linux/rpm-fedora.sh`, `.Containerfile` | Builds the rpm inside a Fedora container. |
| `linux/stream-health-local.sh` | Daily check that YouTube still streams a whole track. |
| `release/release.sh`, `announce.sh` | The signed release flow inherited from Limusic. Lantun releases come from pushing a `lantun-v*` tag instead. |
