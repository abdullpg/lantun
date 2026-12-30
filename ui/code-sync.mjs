#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();

// Folder yang selalu dilewati
const IGNORE_DIRS = new Set([
  'node_modules',
  '.svelte-kit',
  '.git',
  'dist',
  'build',
  'target',
  '.code-sync-backup',
  'static',
  'public',
]);

// Ekstensi kode/teks yang ikut digabungkan
const ALLOWED_EXTS = new Set([
  '.svelte',
  '.ts',
  '.js',
  '.mjs',
  '.cjs',
  '.css',
  '.scss',
  '.html',
  '.glsl',
  '.vert',
  '.frag',
  '.wgsl',
  '.json',
  '.rs',
  '.toml',
]);

// File konfigurasi di root yang otomatis ikut di-pack jika ada
const ROOT_CONFIG_FILES = [
  'package.json',
  'svelte.config.js',
  'vite.config.ts',
  'vite.config.js',
  'tsconfig.json',
  'tailwind.config.ts',
  'tailwind.config.js',
  'Cargo.toml',
];

const MAX_FILE_SIZE_BYTES = 500 * 1024; // Lewati file > 500 KB (mis. data dump)

function toPosix(p) {
  return p.split(path.sep).join('/');
}

function walkDir(dir, fileList = []) {
  if (!fs.existsSync(dir)) return fileList;
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  entries.sort((a, b) => a.name.localeCompare(b.name));

  for (const entry of entries) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!IGNORE_DIRS.has(entry.name)) {
        walkDir(fullPath, fileList);
      }
    } else if (entry.isFile()) {
      const ext = path.extname(entry.name).toLowerCase();
      if (!ALLOWED_EXTS.has(ext)) continue;
      if (entry.name.endsWith('.d.ts') || entry.name === 'code-sync.mjs') continue;

      const stat = fs.statSync(fullPath);
      if (stat.size > MAX_FILE_SIZE_BYTES) {
        console.log(`⚠️  Dilewati (>500KB): ${toPosix(path.relative(ROOT, fullPath))}`);
        continue;
      }
      fileList.push(fullPath);
    }
  }
  return fileList;
}

function pack({ targetDir = 'src', outFile = 'lantun-src.txt' }) {
  const files = [];

  // Sertakan file config di root jika pack dari default 'src'
  if (targetDir === 'src') {
    for (const cfg of ROOT_CONFIG_FILES) {
      const fullCfg = path.join(ROOT, cfg);
      if (fs.existsSync(fullCfg) && fs.statSync(fullCfg).isFile()) {
        files.push(fullCfg);
      }
    }
  }

  walkDir(path.resolve(ROOT, targetDir), files);

  if (files.length === 0) {
    console.error(`❌ Tidak ada file kode ditemukan di folder "${targetDir}".`);
    process.exit(1);
  }

  const relPaths = files.map((f) => toPosix(path.relative(ROOT, f)));

  let output = '';
  output += `=== PROJECT BUNDLE (${files.length} files) ===\n`;
  output += `Generated: ${new Date().toISOString()}\n`;
  output += `\n--- FILE TREE ---\n`;
  output += relPaths.map((p) => `- ${p}`).join('\n') + '\n';
  output += `--- END FILE TREE ---\n\n`;

  for (const fullPath of files) {
    const relPath = toPosix(path.relative(ROOT, fullPath));
    const raw = fs.readFileSync(fullPath, 'utf8').replace(/\r\n/g, '\n');
    output += `<<<FILE_START: ${relPath}>>>\n`;
    output += `${raw}\n`;
    output += `<<<FILE_END: ${relPath}>>>\n\n`;
  }

  const outPath = path.resolve(ROOT, outFile);
  fs.writeFileSync(outPath, output, 'utf8');

  const sizeKB = (Buffer.byteLength(output, 'utf8') / 1024).toFixed(1);
  console.log(`✅ Berhasil digabung!`);
  console.log(`   File   : ${outFile} (${sizeKB} KB)`);
  console.log(`   Jumlah : ${files.length} file kode`);
}

function unpack({ inFile, dryRun = false }) {
  const inPath = path.resolve(ROOT, inFile);
  if (!fs.existsSync(inPath)) {
    console.error(`❌ File "${inFile}" tidak ditemukan.`);
    process.exit(1);
  }

  const text = fs.readFileSync(inPath, 'utf8');
  const lines = text.split(/\r?\n/);

  const extracted = [];
  let currentPath = null;
  let buffer = [];

  for (const line of lines) {
    const startMatch = line.match(/^<<<FILE_START:\s*(.+?)>>>$/);
    if (startMatch && currentPath === null) {
      currentPath = startMatch[1].trim();
      buffer = [];
      continue;
    }

    const endMatch = line.match(/^<<<FILE_END:\s*(.+?)>>>$/);
    if (endMatch && currentPath !== null && endMatch[1].trim() === currentPath) {
      extracted.push({ relPath: currentPath, content: buffer.join('\n') });
      currentPath = null;
      buffer = [];
      continue;
    }

    if (currentPath !== null) {
      buffer.push(line);
    }
  }

  if (currentPath !== null) {
    console.error(`⚠️  Peringatan: Blok "${currentPath}" tidak memiliki penutup <<<FILE_END>>> dan dilewati.`);
  }

  if (extracted.length === 0) {
    console.error('❌ Tidak ditemukan blok <<<FILE_START: ...>>> yang valid di file tersebut.');
    process.exit(1);
  }

  const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
  const backupRoot = path.join(ROOT, '.code-sync-backup', timestamp);

  let created = 0;
  let updated = 0;
  let skipped = 0;
  let backupUsed = false;

  for (const item of extracted) {
    const safeTarget = path.resolve(ROOT, item.relPath);
    const relativeCheck = path.relative(ROOT, safeTarget);

    // Pengaman agar tidak bisa menulis di luar folder proyek
    if (relativeCheck.startsWith('..') || path.isAbsolute(relativeCheck)) {
      console.error(`⛔ Dilewati (path tidak aman): ${item.relPath}`);
      continue;
    }

    const exists = fs.existsSync(safeTarget);
    if (exists) {
      const oldContent = fs.readFileSync(safeTarget, 'utf8').replace(/\r\n/g, '\n');
      if (oldContent === item.content) {
        skipped++;
        continue;
      }

      if (dryRun) {
        console.log(`[DRY-RUN] Akan diubah : ${item.relPath}`);
      } else {
        // Backup otomatis sebelum menimpa
        const backupTarget = path.join(backupRoot, relativeCheck);
        fs.mkdirSync(path.dirname(backupTarget), { recursive: true });
        fs.copyFileSync(safeTarget, backupTarget);
        backupUsed = true;

        fs.writeFileSync(safeTarget, item.content, 'utf8');
        console.log(`🔄 Diubah : ${item.relPath}`);
      }
      updated++;
    } else {
      if (dryRun) {
        console.log(`[DRY-RUN] Akan dibuat : ${item.relPath}`);
      } else {
        fs.mkdirSync(path.dirname(safeTarget), { recursive: true });
        fs.writeFileSync(safeTarget, item.content, 'utf8');
        console.log(`✨ Dibuat : ${item.relPath}`);
      }
      created++;
    }
  }

  console.log('\n--- RINGKASAN ---');
  console.log(`Mode    : ${dryRun ? 'SIMULASI (--dry-run), belum ada file yang diubah' : 'TERAPKAN'}`);
  console.log(`Dibuat  : ${created} file`);
  console.log(`Diubah  : ${updated} file`);
  console.log(`Sama    : ${skipped} file (dilewati)`);
  if (backupUsed) {
    console.log(`Backup  : .code-sync-backup/${timestamp}`);
  }
}

// --- Parser argumen CLI sederhana ---
const args = process.argv.slice(2);
const cmd = args[0];

if (cmd === 'pack') {
  const dirIdx = args.indexOf('--dir');
  const outIdx = args.indexOf('--out');
  const targetDir = dirIdx !== -1 ? args[dirIdx + 1] : 'src';
  const outFile = outIdx !== -1 ? args[outIdx + 1] : 'lantun-src.txt';
  pack({ targetDir, outFile });
} else if (cmd === 'unpack') {
  const inFile = args[1];
  const dryRun = args.includes('--dry-run');
  if (!inFile || inFile.startsWith('--')) {
    console.error('Cara pakai: node code-sync.mjs unpack <nama-file.txt> [--dry-run]');
    process.exit(1);
  }
  unpack({ inFile, dryRun });
} else {
  console.log(`
Cara pakai code-sync.mjs:

  1. Gabungkan semua kode di folder src/ menjadi 1 file .txt:
     node code-sync.mjs pack

  2. Gabungkan folder tertentu saja (opsional):
     node code-sync.mjs pack --dir src/lib/kinetic --out kinetic.txt

  3. Cek perubahan dulu tanpa menimpa file (simulasi aman):
     node code-sync.mjs unpack hasil-revisi.txt --dry-run

  4. Pecah ulang & terapkan perubahan ke folder asli (otomatis backup):
     node code-sync.mjs unpack hasil-revisi.txt
`);
}
