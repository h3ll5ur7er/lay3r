# lay3r frontend

Angular 22 (standalone, signals, zoneless). See [docs/Development/Coding-guidelines.md](../docs/Development/Coding-guidelines.md).

```bash
npm install
npm start
```

`npm start` runs the dev server on http://localhost:4200 with the simulated fleet (M1).

```bash
npm test
```

`npm test` runs the unit tests (Vitest).

```bash
npm run build && npm run e2e
```

This builds the app and runs the end-to-end tests (Playwright, desktop and phone).

Structure: `core/` (fleet contract, simulated fleet, formatting), `design-system/` (tokens in `styles.css`, icons, layer-fill progress, generated art), `features/` (one folder per area).
