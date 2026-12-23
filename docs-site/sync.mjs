import { readFileSync, writeFileSync, copyFileSync, mkdirSync } from 'node:fs';

const scoring = readFileSync('../docs/SCORING.md', 'utf8').replaceAll('\r', '');
writeFileSync('src/content/docs/scoring.md', `---
title: How scoring works
description: Understand security points, version lag, maintenance age and the dependency graph multiplier.
---

${scoring.slice(scoring.indexOf('Every crate scores'))}`);
mkdirSync('public/assets', { recursive: true });
for (const name of ['demo-explain.svg', 'demo-report.svg']) {
  copyFileSync('../docs/assets/' + name, 'public/assets/' + name);
}
copyFileSync('../docs/robots.txt', 'public/robots.txt');
