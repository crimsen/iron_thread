// Generates docs/updates/windows/latest.json for the in-app updater (#34).
//
// The updater endpoint (see tauri.windows.conf.json) fetches this static manifest
// from GitHub Pages. Run after building the NSIS setup + its .sig file:
//
//   node scripts/generate-updater-manifest.mjs \
//     --version 1.3.0 \
//     --sig src-tauri/target/release/bundle/nsis/iron_thread_1.3.0_x64-setup.exe.sig \
//     --url https://github.com/crimsen/iron_thread/releases/download/v1.3.0/iron_thread_1.3.0_x64-setup.exe \
//     --notes "Fehlerbehebungen und Verbesserungen."
//
// The written file is committed so GitHub Pages serves it.

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

const args = {};
for (let i = 2; i < process.argv.length; i += 2) {
  const flag = process.argv[i];
  const value = process.argv[i + 1];
  if (!flag?.startsWith('--') || value === undefined) {
    console.error(`Ungültiges Argument: ${flag}`);
    process.exit(1);
  }
  args[flag.slice(2)] = value;
}

for (const name of ['version', 'sig', 'url', 'notes']) {
  if (!args[name]) {
    console.error(`Fehlendes Pflichtargument: --${name}`);
    process.exit(1);
  }
}

let signature;
try {
  signature = readFileSync(args.sig, 'utf8').trim();
} catch (err) {
  console.error(`Signaturdatei nicht lesbar (${args.sig}): ${err.message}`);
  process.exit(1);
}

const manifest = {
  version: args.version,
  notes: args.notes,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature,
      url: args.url,
    },
  },
};

const outDir = join(root, 'docs', 'updates', 'windows');
mkdirSync(outDir, { recursive: true });
const outPath = join(outDir, 'latest.json');
writeFileSync(outPath, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`manifest written: ${outPath}`);
