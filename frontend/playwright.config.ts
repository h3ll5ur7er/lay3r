import { defineConfig } from '@playwright/test';

/** E2E tests against the production build with the simulated fleet (M1). Run `npm run build` first. */
export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  use: { baseURL: 'http://localhost:4321', trace: 'off' },
  webServer: { command: 'node e2e/serve.mjs 4321', url: 'http://localhost:4321', reuseExistingServer: true },
  projects: [
    { name: 'desktop', use: { viewport: { width: 1440, height: 900 } } },
    { name: 'phone', use: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } },
  ],
});
