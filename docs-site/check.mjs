import { existsSync, readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = '../site';
const base = '/cargo-depcheck/';
const origin = 'https://debrajrout.github.io';
const urls = [];
const pages = new Map();

function readPage(path) {
  if (!pages.has(path)) {
    const html = readFileSync(path, 'utf8');
    const ids = new Set();
    for (const [, , id] of html.matchAll(/<[a-z][^>]*?\sid\s*=\s*(["'])(.*?)\1/gi)) {
      ids.add(id);
    }
    pages.set(path, { html, ids });
  }
  return pages.get(path);
}

for (const slug of ['scoring', 'vs-cargo-audit']) {
  const url = base + slug + '/';
  writeFileSync(join(root, slug + '.html'), `<!doctype html><html lang="en"><meta charset="utf-8"><title>cargo-depcheck</title><link rel="canonical" href="${origin + url}"><meta http-equiv="refresh" content="0;url=${url}"><a href="${url}">Continue to the guide</a></html>`);
}
for (const file of readdirSync(root, {recursive:true})) {
  if (!file.endsWith('index.html')) continue;
  const url = origin + base + file.replaceAll('\\', '/').slice(0,-10);
  const { html } = readPage(join(root, file));
  urls.push(url);
  // Smart punctuation turns --flag into a dash, which breaks copied commands.
  const dash = html.match(/<code[^>]*>[^<]*\s[\u2013\u2014][a-z][^<]*/);
  if (dash) throw Error(file + ' has a dash in place of -- in: ' + dash[0]);
  for (const [,ref] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    const link = new URL(ref, url);
    if (link.origin !== origin) continue;
    if (!link.pathname.startsWith(base)) throw Error(file + ' outside site: ' + ref);
    const dest = join(root, link.pathname.slice(base.length), link.pathname.endsWith('/') ? 'index.html' : '');
    const stat = statSync(dest, { throwIfNoEntry: false });
    if (!stat) throw Error(file + ' broken link: ' + ref);
    if (!link.hash) continue;
    const target = stat.isDirectory() ? join(dest, 'index.html') : dest;
    if (!target.endsWith('.html')) continue;
    if (stat.isDirectory() && !existsSync(target)) throw Error(file + ' broken link: ' + ref);
    let id;
    try {
      id = decodeURIComponent(link.hash.slice(1));
    } catch {
      throw Error(file + ' invalid fragment: ' + ref);
    }
    if (!readPage(target).ids.has(id)) throw Error(file + ' missing anchor: ' + ref);
  }
}
if (urls.length < 12 || !existsSync(join(root,'pagefind/pagefind.js'))) throw Error('Incomplete site');
writeFileSync(join(root,'.nojekyll'), '');
writeFileSync(join(root,'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls.sort().map(url => '<url><loc>' + url + '</loc></url>').join('\n')}
</urlset>`);
console.log('Verified local links and search assets for', urls.length, 'pages');
