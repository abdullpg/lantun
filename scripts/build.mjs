// Build installer Windows lewat satu pintu: scripts/windows/build.ps1
// (env libmpv/vcruntime + check-imports sudah diurus di sana).
// Pakai: node scripts/build.mjs [--nsis|--msi|--all|--setup]   (default: nsis)
// Setiap build (kecuali --msi) juga menghasilkan LantunSetup. --setup hanya membungkus ulang
// LantunSetup dari hasil build terakhir.
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const arg = process.argv[2] ?? "--nsis";
const bundles = arg === "--all" ? "" : arg === "--msi" ? "msi" : "nsis";

function run(cmd, args, env) {
	const r = spawnSync(cmd, args, { cwd: root, stdio: "inherit", env: { ...process.env, ...env } });
	if (r.status !== 0) process.exit(r.status ?? 1);
}

if (arg !== "--setup") {
	const jt = join(process.env.USERPROFILE ?? "C:\\Users\\Administrator", ".cargo", "bin", "jt.exe");
	const ps = join(root, "scripts", "windows", "build.ps1");
	// build Windows makan 10-15 menit; timeout jt harus di atas itu
	const args = ["run", "--timeout", "3600", "--", "powershell", "-NoProfile", "-File", ps];
	if (bundles) args.push("-Bundles", bundles);
	run(existsSync(jt) ? jt : "jt", args);
}

const ver = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8")).version;
console.log("\nVersi:", ver, "→ target/release/bundle/");

if (arg !== "--msi") {
	const stage = join(root, "target", "setup-payload");
	rmSync(stage, { recursive: true, force: true });
	mkdirSync(stage, { recursive: true });
	cpSync(join(root, "target", "release", "lantun.exe"), join(stage, "lantun.exe"));
	for (const name of ["libmpv-2.dll", "vcruntime"])
		cpSync(join(root, "src-tauri", name), join(stage, name), {
			recursive: true,
			filter: (from) => !from.endsWith(".gitkeep"),
		});
	run("node", [join(root, "installer", "data.mjs")]);
	run("cargo", ["build", "--release", "--manifest-path", join(root, "installer", "Cargo.toml")], {
		CARGO_TARGET_DIR: join(root, "target"),
	});
	const out = join(root, "target", "release", "bundle", "lantun-setup", `LantunSetup_${ver}_x64.exe`);
	mkdirSync(dirname(out), { recursive: true });
	// setup yang sudah dibangun membungkus dirinya sendiri (LZMA, sekitar 2 menit)
	run(join(root, "target", "release", "lantun-setup.exe"), ["--pack", stage, "--out", out]);
	console.log("LantunSetup →", out, `(${(statSync(out).size / 2 ** 20).toFixed(1)} MB)`);
}
