import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({
  site: 'https://debrajrout.github.io',
  base: '/cargo-depcheck',
  outDir: '../site',
  trailingSlash: 'always',
  integrations: [starlight({
    title: 'cargo-depcheck',
    logo: { src: './public/mark.svg', alt: '' },
    favicon: '/mark.svg',
    social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/debrajrout/cargo-depcheck' }],
    components: { Hero: './src/components/Hero.astro' },
    editLink: { baseUrl: 'https://github.com/debrajrout/cargo-depcheck/edit/main/docs-site/' },
    head: [
      { tag: 'meta', attrs: { property: 'og:image', content: 'https://debrajrout.github.io/cargo-depcheck/social.png' } },
      { tag: 'meta', attrs: { property: 'og:image:alt', content: 'cargo-depcheck: which crate should you fix first?' } },
    ],
    customCss: ['./src/styles/site.css'],
    sidebar: [
      { label: 'Start here', items: ['quickstart', 'report', 'explain'] },
      { label: 'Workflows', items: ['upgrades', 'baselines', 'ci', 'configuration'] },
      { label: 'Reference', items: ['commands', 'scoring', 'vs-cargo-audit', 'troubleshooting'] },
    ],
  })],
});
