import { defineConfig, devices } from '@playwright/test';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const url = 'http://127.0.0.1:4173';

export default defineConfig({
  testDir: './e2e',
  forbidOnly: true,
  retries: 0,
  use: { baseURL: url, trace: 'retain-on-failure' },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: {
    command: 'npm run build && cd ../backend && cargo run --locked --release',
    url: `${url}/health`,
    timeout: 240_000,
    reuseExistingServer: false,
    env: {
      SKILLKEEPER_BIND_ADDR: '127.0.0.1:4173',
      SKILLKEEPER_STATIC_DIR: '../frontend/dist',
      SKILLKEEPER_AI_ENABLED: 'false',
      // A fresh database per run, so first-run setup is always available.
      SKILLKEEPER_DATA_DIR: mkdtempSync(join(tmpdir(), 'skillkeeper-e2e-')),
      SKILLKEEPER_SETUP_TOKEN: 'e2e-setup-token-only',
    },
  },
});
