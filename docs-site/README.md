# cargo-depcheck documentation

[Public guide](https://debrajrout.github.io/cargo-depcheck/)

Use Node 24 and run these commands from this directory.

```sh
npm ci
npm run dev
npm run build
npm run preview
```

Edit the pages in `src/content/docs/` and the sidebar in `astro.config.mjs`.
The build imports the scoring reference and demo SVGs from `../docs/`.
Keep examples aligned with the published CLI. The build verifies local links,
including links to element IDs in HTML pages, generates compatibility redirects
for the two original HTML URLs and checks that Pagefind generated the search index.

The initial release is served from the root of the `gh-pages` branch.
The Documentation site workflow checks pull requests and deploys the built
`../site/` artifact from main. Use the workflow on main for subsequent updates.

The SVG optimizer uses overrides for css-select and css-what to pick up
security fixes. Recheck them when upgrading Astro or SVGO. Run `npm audit`
and build from a clean checkout before removing the overrides.
