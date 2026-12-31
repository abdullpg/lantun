#!/usr/bin/env node
/**
 * code-sync.mjs v2.1.1
 * Robust bundle pack/unpack: auto-detect UTF-8/UTF-16 (PowerShell), toleran terhadap raw patch AI.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import process from 'node:process';

const ROOT = fs.realpathSync(process.cwd());
const VERSION = '2.1.1';

const CONFIG = {
  ignoreDirs: new Set([
    'node_modules', '.git', '.svelte-kit',
    'dist', 'build', 'target', 'coverage',
    '.code-sync-backup', '.cache', '.turbo',
    '.vercel', '.next', '.nuxt',
    'vendor', 'playwright-report', 'test-results'
  ]),
  allowedExtensions: new Set([
    '.svelte', '.ts', '.tsx', '.js', '.jsx',
    '.mjs', '.cjs', '.css', '.scss', '.sass',
    '.html', '.glsl', '.vert', '.frag', '.wgsl',
    '.json', '.jsonc', '.rs', '.toml',
    '.md', '.mdx', '.yaml', '.yml',
    '.xml', '.svg', '.sh', '.py'
  ]),
  rootFiles: [
    'package.json', 'pnpm-lock.yaml',
    'svelte.config.js', 'svelte.config.ts',
    'vite.config.ts', 'vite.config.js',
    'tsconfig.json', 'jsconfig.json',
    'eslint.config.js', 'eslint.config.mjs',
    '.prettierrc', '.prettierrc.json',
    'prettier.config.js', 'prettier.config.mjs',
    'tailwind.config.ts', 'tailwind.config.js',
    'postcss.config.js', 'postcss.config.mjs',
    'Cargo.toml'
  ],
  maxFileSize: 1024 * 1024,
  maxBundleSize: 100 * 1024 * 1024
};

class SyncError extends Error {
  constructor(message) { super(message); this.name = 'SyncError'; }
}

// ---- utils ----
function log(msg) { console.log(msg); }
function fail(msg) { console.error(`\nERROR: ${msg}`); process.exitCode = 1; }
function posix(v) { return v.split(path.sep).join('/'); }
function sha256(d) { return crypto.createHash('sha256').update(d).digest('hex'); }

function isInside(parent, target) {
  const rel = path.relative(parent, target);
  return rel === '' ||
    (!rel.startsWith(`..${path.sep}`) && rel !== '..' && !path.isAbsolute(rel));
}

function resolveSafePath(relativePath) {
  if (typeof relativePath !== 'string' || !relativePath || relativePath.includes('\0')) {
    throw new SyncError(`Invalid path: ${String(relativePath).slice(0, 80)}`);
  }
  let normalized = relativePath.replace(/\\/g, '/').trim();
  normalized = normalized.replace(/^(\.\/)+/, '');
  if (path.posix.isAbsolute(normalized) || /^[a-zA-Z]:/.test(normalized)) {
    throw new SyncError(`Absolute path not allowed: ${relativePath}`);
  }
  const canon = path.posix.normalize(normalized);
  if (canon === '.' || canon === '..' || canon.startsWith('../')) {
    throw new SyncError(`Unsafe path: ${relativePath}`);
  }
  const absolute = path.resolve(ROOT, ...canon.split('/'));
  if (!isInside(ROOT, absolute) || absolute === ROOT) {
    throw new SyncError(`Path escapes project: ${relativePath}`);
  }
  return { absolute, relative: canon };
}

function assertNoSymlinks(target, allowMissing = true) {
  const relative = path.relative(ROOT, target);
  const parts = relative.split(path.sep).filter(Boolean);
  let current = ROOT;
  for (let i = 0; i < parts.length; i++) {
    current = path.join(current, parts[i]);
    if (!fs.existsSync(current)) {
      if (allowMissing) return;
      throw new SyncError(`Missing path: ${current}`);
    }
    const stat = fs.lstatSync(current);
    if (stat.isSymbolicLink()) {
      throw new SyncError(`Symlink rejected: ${posix(path.relative(ROOT, current))}`);
    }
    if (i < parts.length - 1 && !stat.isDirectory()) {
      throw new SyncError(`Parent is not a directory: ${current}`);
    }
  }
}

// ---- encoding auto-detect (fix PowerShell UTF-16LE / BOM) ----
function decodeBuffer(buf) {
  if (buf.length >= 3 && buf[0] === 0xef && buf[1] === 0xbb && buf[2] === 0xbf) {
    return { text: buf.subarray(3).toString('utf8'), encoding: 'utf8-bom' };
  }
  if (buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe) {
    return { text: buf.subarray(2).toString('utf16le'), encoding: 'utf16le-bom' };
  }
  if (buf.length >= 2 && buf[0] === 0xfe && buf[1] === 0xff) {
    const swapped = Buffer.allocUnsafe(buf.length - 2);
    for (let i = 2; i + 1 < buf.length; i += 2) {
      swapped[i - 2] = buf[i + 1];
      swapped[i - 1] = buf[i];
    }
    return { text: swapped.toString('utf16le'), encoding: 'utf16be-bom' };
  }
  // Heuristik UTF-16LE tanpa BOM
  const sample = Math.min(buf.length, 200);
  if (sample >= 8) {
    let oddNulls = 0;
    let evenNulls = 0;
    for (let i = 0; i < sample; i++) {
      if (buf[i] === 0) {
        if (i % 2 === 1) oddNulls++;
        else evenNulls++;
      }
    }
    if (oddNulls > sample * 0.25 && evenNulls < sample * 0.05) {
      return { text: buf.toString('utf16le'), encoding: 'utf16le' };
    }
  }
  return { text: buf.toString('utf8'), encoding: 'utf8' };
}

// ---- newline ----
function getNewline(content) { return content.includes('\r\n') ? 'CRLF' : 'LF'; }
function normalizeContent(c) { return c.replace(/\r\n/g, '\n').replace(/\r/g, '\n'); }
function restoreNewline(c, t) { return t === 'CRLF' ? c.replace(/\n/g, '\r\n') : c; }

// ---- escaping ----
// Lines the parser would take for a tag (it ignores wrapping backticks), and already-escaped ones.
const NEEDS_ESCAPE = /^(`*<<<FILE_(START|END):|\\+`*<<<)/;
function escapeContent(content) {
  return content.split('\n')
    .map(line => NEEDS_ESCAPE.test(line.trimStart()) ? '\\' + line : line)
    .join('\n');
}
function unescapeContent(content) {
  return content.split('\n')
    .map(line => line.startsWith('\\') && NEEDS_ESCAPE.test(line.slice(1).trimStart()) ? line.slice(1) : line)
    .join('\n');
}

// ---- file walking ----
function shouldIgnore(rel, opt) {
  const parts = rel.split('/');
  if (parts.some(p => CONFIG.ignoreDirs.has(p))) return true;
  if (opt.exclude?.some(p => rel === p || rel.startsWith(p.replace(/\/$/, '') + '/'))) return true;
  if (opt.include?.length) {
    // Folders on the way to an included path must stay walkable.
    return !opt.include.some(raw => {
      const p = raw.replace(/\\/g, '/').replace(/\/$/, '');
      return rel === p || rel.startsWith(p + '/') || p.startsWith(rel + '/');
    });
  }
  return false;
}

function walk(dir, opt, out = []) {
  const entries = fs.readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => a.name.localeCompare(b.name));
  for (const e of entries) {
    const abs = path.join(dir, e.name);
    const rel = posix(path.relative(ROOT, abs));
    if (shouldIgnore(rel, opt)) continue;
    if (e.isSymbolicLink()) { log(`SKIP symlink: ${rel}`); continue; }
    if (e.isDirectory()) { walk(abs, opt, out); continue; }
    if (!e.isFile()) continue;
    const ext = path.extname(e.name).toLowerCase();
    if (!CONFIG.allowedExtensions.has(ext)) continue;
    if (e.name.endsWith('.d.ts')) continue;
    if (e.name === 'code-sync.mjs') continue;
    const stat = fs.statSync(abs);
    if (stat.size > CONFIG.maxFileSize) { log(`SKIP oversized: ${rel}`); continue; }
    out.push(abs);
  }
  return out;
}

function collectFiles(dir, opt = {}) {
  const t = path.resolve(ROOT, dir);
  if (!isInside(ROOT, t)) throw new SyncError('Target outside project.');
  if (!fs.existsSync(t) || !fs.statSync(t).isDirectory()) {
    throw new SyncError(`Directory not found: ${dir}`);
  }
  assertNoSymlinks(t, false);
  return walk(t, opt);
}

// ---- arg parsing ----
function parseArgs(args) {
  const out = { positional: [], options: {}, flags: new Set() };
  const repeatable = new Set(['--include', '--exclude']);
  const knownFlags = new Set(['--dry-run', '--force', '--no-backup', '--strict', '--json', '--quiet']);
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (!a.startsWith('--')) { out.positional.push(a); continue; }
    if (knownFlags.has(a)) { out.flags.add(a); continue; }
    const v = args[i + 1];
    if (!v || v.startsWith('--')) throw new SyncError(`Option needs value: ${a}`);
    if (repeatable.has(a)) (out.options[a] ||= []).push(v);
    else out.options[a] = v;
    i++;
  }
  return out;
}

// ---- atomic write ----
function atomicWrite(target, content) {
  const tmp = `${target}.codesync-${crypto.randomUUID()}.tmp`;
  try {
    fs.writeFileSync(tmp, content, { encoding: 'utf8', flag: 'wx' });
    fs.renameSync(tmp, target);
  } catch (e) {
    try { if (fs.existsSync(tmp)) fs.unlinkSync(tmp); } catch {}
    throw e;
  }
}

// ---- pack ----
function createBundle(files, outputFile) {
  const records = [];
  const seen = new Set();
  for (const abs of files) {
    const rel = posix(path.relative(ROOT, abs));
    if (seen.has(rel)) continue;
    seen.add(rel);
    const raw = fs.readFileSync(abs, 'utf8');
    if (raw.includes('\0')) { log(`SKIP binary: ${rel}`); continue; }
    const norm = normalizeContent(raw);
    records.push({
      path: rel,
      newline: getNewline(raw),
      hash: sha256(Buffer.from(raw, 'utf8')),
      content: norm
    });
  }
  const tree = records.map(r => `- ${r.path}`).join('\n');
  let out = [
    '<<<CODE_SYNC_BUNDLE:2>>>',
    `VERSION: ${VERSION}`,
    `GENERATED: ${new Date().toISOString()}`,
    `FILES: ${records.length}`,
    '',
    '<<<FILE_TREE>>>', tree, '<<<END_FILE_TREE>>>', ''
  ].join('\n');
  for (const item of records) {
    out += `<<<FILE_START: ${item.path} | newline=${item.newline} | sha256=${item.hash}>>>\n`;
    out += escapeContent(item.content);
    out += '\n';
    out += `<<<FILE_END: ${item.path}>>>\n\n`;
  }
  if (Buffer.byteLength(out, 'utf8') > CONFIG.maxBundleSize) {
    throw new SyncError('Bundle exceeds max size.');
  }
  const target = path.resolve(ROOT, outputFile);
  if (!isInside(ROOT, target) || target === ROOT) {
    throw new SyncError('Output must be inside project.');
  }
  assertNoSymlinks(target);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  atomicWrite(target, out);
  log('\nBUNDLE CREATED');
  log(`Files : ${records.length}`);
  log(`Size  : ${(Buffer.byteLength(out) / 1024).toFixed(2)} KB`);
  log(`Output: ${posix(path.relative(ROOT, target))}`);
}

// ---- robust parser ----
function parseFileStartPayload(payload) {
  if (!payload) return null;
  const parts = payload.split('|').map(s => s.trim());
  const relative = parts[0];
  if (!relative) return null;
  let newline = null;
  let hash = null;
  for (let i = 1; i < parts.length; i++) {
    const meta = parts[i];
    if (!meta) continue;
    const nl = meta.match(/^newline\s*[:=]\s*(LF|CRLF)$/i);
    if (nl) { newline = nl[1].toUpperCase(); continue; }
    const hm = meta.match(/^(?:sha256|hash)\s*[:=]\s*([a-f0-9]{8,})$/i);
    if (hm) { hash = hm[1].toLowerCase(); continue; }
  }
  return { relative, newline, hash };
}

function parseBundle(bundleObj, options = {}) {
  const { text: rawBundle, encoding, bytes } =
    typeof bundleObj === 'string'
      ? { text: bundleObj, encoding: 'utf8', bytes: Buffer.byteLength(bundleObj, 'utf8') }
      : bundleObj;

  const strict = options.strict === true;
  const text = rawBundle.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  const lines = text.split('\n');
  const records = [];
  const seen = new Set();
  const warnings = [];
  let current = null;
  let buffer = [];

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const marker = line.trim().replace(/^`+|`+$/g, '').trim();

    if (!current) {
      if (/^<<<CODE_SYNC_BUNDLE:\d+>>>$/.test(marker)) continue;
      if (/^(VERSION|GENERATED|FILES):/.test(marker)) continue;
      if (/^=== PROJECT BUNDLE/.test(marker)) continue;
      if (/^Generated:/.test(marker)) continue;
      if (marker === '<<<FILE_TREE>>>' || marker === '<<<END_FILE_TREE>>>') continue;
      if (marker === '--- FILE TREE ---' || marker === '--- END FILE TREE ---') continue;

      const m = marker.match(/^<<<FILE_START:\s*(.+?)\s*>>>$/);
      if (m) {
        const parsed = parseFileStartPayload(m[1]);
        if (!parsed || !parsed.relative) {
          warnings.push(`Line ${i + 1}: malformed FILE_START`);
          continue;
        }
        try {
          const resolved = resolveSafePath(parsed.relative);
          if (seen.has(resolved.relative)) {
            warnings.push(`Line ${i + 1}: duplicate "${resolved.relative}" skipped`);
            continue;
          }
          seen.add(resolved.relative);
          current = {
            path: resolved.relative,
            newline: parsed.newline,
            hash: parsed.hash,
            startLine: i + 1
          };
          buffer = [];
        } catch (err) {
          warnings.push(`Line ${i + 1}: invalid path "${parsed.relative}": ${err.message}`);
        }
        continue;
      }
      continue;
    }

    const m = marker.match(/^<<<FILE_END:\s*(.+?)\s*>>>$/);
    if (m) {
      const endRaw = m[1].split('|')[0].trim();
      let endPath;
      try { endPath = resolveSafePath(endRaw).relative; }
      catch { endPath = endRaw; }

      if (endPath !== current.path) {
        warnings.push(`Line ${i + 1}: FILE_END mismatch (expected "${current.path}", got "${endPath}") — treating as content`);
        buffer.push(line);
        continue;
      }

      const contentLF = unescapeContent(buffer.join('\n'));
      let finalContent = contentLF;
      if (current.newline === 'CRLF') finalContent = restoreNewline(contentLF, 'CRLF');

      let verified = false;
      if (current.hash) {
        if (current.hash.length !== 64) {
          warnings.push(`"${current.path}": hash length ${current.hash.length} (!=64), skipping verify`);
        } else {
          const candidates = [
            { c: finalContent, h: sha256(Buffer.from(finalContent, 'utf8')) },
            { c: contentLF,    h: sha256(Buffer.from(contentLF, 'utf8')) },
            { c: restoreNewline(contentLF, 'CRLF'), h: sha256(Buffer.from(restoreNewline(contentLF, 'CRLF'), 'utf8')) }
          ];
          const hit = candidates.find(x => x.h === current.hash);
          if (hit) { verified = true; finalContent = hit.c; }
          else if (strict) throw new SyncError(`Integrity check failed: ${current.path}`);
          else warnings.push(`"${current.path}": hash mismatch (accepted)`);
        }
      }

      records.push({ path: current.path, content: finalContent, hash: current.hash, verified });
      current = null;
      buffer = [];
      continue;
    }

    buffer.push(line);
  }

  if (current) {
    const msg = `Unclosed block "${current.path}" (line ${current.startLine})`;
    if (strict) throw new SyncError(msg);
    // A cut-off reply must not overwrite a whole file with half of one.
    warnings.push(`${msg} — SKIPPED (file left untouched)`);
  }

  if (warnings.length) {
    log('\n--- PARSER NOTES ---');
    for (const w of warnings) log(`  ! ${w}`);
  }
  if (records.length === 0) {
    const preview = text.trim().slice(0, 140).replace(/\n/g, '\\n');
    throw new SyncError(
      `No valid file entries found (size=${bytes}B, encoding=${encoding}).\n` +
      `Preview: ${preview || '(empty file)'}\n` +
      'Expected format:\n' +
      '  <<<FILE_START: path [| meta]>>>\n' +
      '  content\n' +
      '  <<<FILE_END: path>>>'
    );
  }
  return records;
}

// ---- read bundle ----
function readBundle(inputFile) {
  const input = path.resolve(ROOT, inputFile);
  if (!isInside(ROOT, input) || input === ROOT) throw new SyncError('Bundle must be inside project.');
  assertNoSymlinks(input, false);
  const stat = fs.statSync(input);
  if (!stat.isFile() || stat.size > CONFIG.maxBundleSize) {
    throw new SyncError('Invalid bundle file or size exceeded.');
  }
  const buf = fs.readFileSync(input);
  const decoded = decodeBuffer(buf);
  return { ...decoded, bytes: stat.size };
}

function createBackup(target, rel, backupRoot) {
  const dest = path.join(backupRoot, ...rel.split('/'));
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.copyFileSync(target, dest);
}

// ---- unpack ----
function unpack(inputFile, options = {}) {
  const bundle = readBundle(inputFile);
  const records = parseBundle(bundle, { strict: options.strict });

  const dryRun = options.dryRun;
  const noBackup = options.noBackup;
  const operations = [];
  const backupRoot = path.join(
    ROOT, '.code-sync-backup',
    new Date().toISOString().replace(/[:.]/g, '-')
  );

  for (const item of records) {
    const resolved = resolveSafePath(item.path);
    const target = resolved.absolute;
    assertNoSymlinks(target);
    const exists = fs.existsSync(target);
    if (exists) {
      const stat = fs.lstatSync(target);
      if (!stat.isFile() || stat.isSymbolicLink()) {
        throw new SyncError(`Target not a regular file: ${item.path}`);
      }
    }
    const oldContent = exists ? fs.readFileSync(target) : null;
    const newContent = Buffer.from(item.content, 'utf8');
    if (oldContent && oldContent.equals(newContent)) {
      operations.push({ ...item, type: 'same', target, oldContent });
      continue;
    }
    operations.push({
      ...item,
      type: exists ? 'update' : 'create',
      target,
      oldContent
    });
  }

  const counts = {
    create: operations.filter(x => x.type === 'create').length,
    update: operations.filter(x => x.type === 'update').length,
    same:   operations.filter(x => x.type === 'same').length
  };

  log(`\nSOURCE: ${inputFile} (${bundle.encoding}, ${bundle.bytes} bytes)`);
  log('\nCHANGE PLAN');
  for (const item of operations) {
    const mark = item.hash && item.verified === false ? ' [hash-mismatch]' : '';
    log(`${item.type.toUpperCase().padEnd(8)} ${item.path}${mark}`);
  }
  log('\nSUMMARY');
  log(`Create : ${counts.create}`);
  log(`Update : ${counts.update}`);
  log(`Same   : ${counts.same}`);

  if (dryRun) {
    log('\nDRY RUN: No files modified.');
    return;
  }
  if (!noBackup && (counts.create + counts.update > 0)) {
    fs.mkdirSync(backupRoot, { recursive: true });
  }

  const completed = [];
  const backedUp = [];
  try {
    for (const item of operations) {
      if (item.type === 'same') continue;
      assertNoSymlinks(item.target);
      if (item.oldContent && !noBackup) {
        createBackup(item.target, item.path, backupRoot);
        backedUp.push(item.path);
      }
      fs.mkdirSync(path.dirname(item.target), { recursive: true });
      atomicWrite(item.target, item.content);
      completed.push(item);
    }
  } catch (error) {
    log('\nWRITE FAILURE: Rolling back...');
    for (const item of completed.reverse()) {
      try {
        if (item.oldContent) atomicWrite(item.target, item.oldContent);
        else if (fs.existsSync(item.target)) fs.unlinkSync(item.target);
      } catch (re) {
        log(`ROLLBACK FAILURE: ${item.path}: ${re.message}`);
      }
    }
    throw new SyncError(`Apply failed (rolled back): ${error.message}`);
  }

  const manifest = {
    version: VERSION,
    timestamp: new Date().toISOString(),
    source: inputFile,
    counts,
    files: operations.map(i => ({
      path: i.path, action: i.type, hash: i.hash, verified: i.verified
    }))
  };
  if (!noBackup) {
    fs.writeFileSync(
      path.join(backupRoot, 'manifest.json'),
      JSON.stringify(manifest, null, 2)
    );
  }

  log('\nAPPLY COMPLETE');
  log(`Updated : ${counts.update}`);
  log(`Created : ${counts.create}`);
  log(`Unchanged: ${counts.same}`);
  if (!noBackup && backedUp.length) {
    log(`Backup  : ${posix(path.relative(ROOT, backupRoot))}`);
  }
}

// ---- verify / diff ----
function verify(inputFile) {
  const bundle = readBundle(inputFile);
  const records = parseBundle(bundle, { strict: false });
  const verified = records.filter(r => r.verified).length;
  const unverified = records.length - verified;
  log('\nBUNDLE VERIFICATION');
  log(`Encoding    : ${bundle.encoding}`);
  log(`Files       : ${records.length}`);
  log(`Verified    : ${verified}`);
  log(`Unverified  : ${unverified}`);
  log(`Total bytes : ${records.reduce((s, r) => s + Buffer.byteLength(r.content), 0)}`);
}

function diff(inputFile) {
  const records = parseBundle(readBundle(inputFile), { strict: false });
  const result = { create: [], update: [], same: [] };
  for (const item of records) {
    const target = resolveSafePath(item.path).absolute;
    assertNoSymlinks(target);
    if (!fs.existsSync(target)) { result.create.push(item.path); continue; }
    if (!fs.lstatSync(target).isFile()) throw new SyncError(`Invalid target: ${item.path}`);
    const cur = fs.readFileSync(target);
    const inc = Buffer.from(item.content, 'utf8');
    if (cur.equals(inc)) result.same.push(item.path);
    else result.update.push(item.path);
  }
  log('\nDIFF REPORT');
  for (const [type, files] of Object.entries(result)) {
    log(`\n${type.toUpperCase()} (${files.length})`);
    for (const f of files) log(`  ${f}`);
  }
}

// ---- help / main ----
function help() {
  console.log(`
CODE SYNC ENGINE ${VERSION}

USAGE
  node code-sync.mjs <command> [options]

COMMANDS
  pack                  Create a source bundle
  unpack <bundle>       Apply bundle changes (v2, v1, atau raw patch AI)
  verify <bundle>       Validate bundle integrity
  diff <bundle>         Preview changes without writing

OPTIONS
  --dir <directory>     Source directory (default: src)
  --out <file>          Bundle output (default: lantun-src.txt)
  --dry-run             Simulate without writing
  --strict              Fail on hash mismatch or missing hash
  --no-backup           Skip automatic backups
  --include <path>      Only include this path
  --exclude <path>      Exclude this path
`);
}

async function main() {
  try {
    const args = parseArgs(process.argv.slice(2));
    const cmd = args.positional[0];
    switch (cmd) {
      case 'pack': {
        const targetDir = args.options['--dir'] || 'src';
        const output = args.options['--out'] || 'lantun-src.txt';
        const include = args.options['--include'] ?? [];
        const exclude = [...(args.options['--exclude'] ?? []), posix(path.relative(ROOT, path.resolve(ROOT, output)))];

        const files = collectFiles(targetDir, { include, exclude });
        const resolved = path.resolve(ROOT, targetDir);
        const relTarget = posix(path.relative(ROOT, resolved));
        if (!include.length && (resolved === ROOT || relTarget === 'src')) {
          for (const cfg of CONFIG.rootFiles) {
            const c = path.join(ROOT, cfg);
            if (fs.existsSync(c) && fs.lstatSync(c).isFile()) files.push(c);
          }
        }
        createBundle([...new Set(files)], output);
        break;
      }
      case 'unpack': {
        if (!args.positional[1]) throw new SyncError('Missing bundle filename.');
        unpack(args.positional[1], {
          dryRun: args.flags.has('--dry-run'),
          noBackup: args.flags.has('--no-backup'),
          strict: args.flags.has('--strict')
        });
        break;
      }
      case 'verify': {
        if (!args.positional[1]) throw new SyncError('Missing bundle filename.');
        verify(args.positional[1]);
        break;
      }
      case 'diff': {
        if (!args.positional[1]) throw new SyncError('Missing bundle filename.');
        diff(args.positional[1]);
        break;
      }
      case 'help':
      case undefined:
        help();
        break;
      default:
        throw new SyncError(`Unknown command: ${cmd}`);
    }
  } catch (e) {
    fail(e.message);
  }
}

main();