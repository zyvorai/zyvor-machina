# Machina docs site

Built with [Docusaurus](https://docusaurus.io/). Serves the marketing site and docs at https://zyvorai.github.io/zyvor-machina/.

## Local development

```bash
npm install
npm start
```

## Build

```bash
npm run build
npm run serve   # preview the production build locally
```

The build fails on broken internal links (`onBrokenLinks: 'throw'`).

## Images

Screenshots and cards are not duplicated into `website/static/`. `docusaurus.config.ts` serves `../assets/ux` and
`../assets/social` through `staticDirectories`, so the README and this site use the same files. Add new screenshots to
`assets/ux/` (`web/scripts/capture-readme-screens.mjs`) and cards to `assets/social/`.

## Downloads

The PDFs on `/resources` live in `website/static/resources/`. They are static files; nothing in the repository regenerates them any more.

## Deployment

`.github/workflows/pages.yml` builds and publishes to GitHub Pages on every push to `main` that touches `website/`,
`assets/ux/` or `assets/social/`. Don't use Docusaurus's `deploy` script; it targets a `gh-pages` branch this repo doesn't use.
