// Build installer Windows lewat satu pintu: scripts/windows/build.ps1
// (env libmpv/vcruntime + check-imports sudah diurus di sana).
// Pakai: node scripts/build.mjs [--nsis|--msi|--all]   (default: nsis)
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const arg = process.argv[2] ?? "--nsis";
const bundles = arg === "--all" ? "" : arg === "--msi" ? "msi" : "nsis";

const jt = join(process.env.USERPROFILE ?? "C:\\Users\\Administrator", ".cargo", "bin", "jt.exe");
const ps = join(root, "scripts", "windows", "build.ps1");
// build Windows makan 10-15 menit; timeout jt harus di atas itu
const args = ["run", "--timeout", "3600", "--", "powershell", "-NoProfile", "-File", ps];
if (bundles) args.push("-Bundles", bundles);
const r = spawnSync(existsSync(jt) ? jt : "jt", args, { cwd: root, stdio: "inherit" });
if (r.status !== 0) process.exit(r.status ?? 1);

const ver = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8")).version;
console.log("\nVersi:", ver, "→ target/release/bundle/");
