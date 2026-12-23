import { defineConfig, devices } from '@playwright/test';
import { join } from 'node:path';

const target = process.env['CARGO_TARGET_DIR'] ?? join(import.meta.dirname, '..', 'target');
const bridge = join(target, 'debug', 'examples', process.platform === 'win32' ? 'bridge.exe' : 'bridge');

export default defineConfig({
  testDir: './e2e',
  forbidOnly: Boolean(process.env['CI']),
  workers: process.env['CI'] ? 2 : 3,
  timeout: 60_000,
  expect: { timeout: 15_000 },
  use: { baseURL: 'http://localhost:4173', viewport: { width: 1440, height: 900 } },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
      testIgnore: 'performance.spec.ts'
    },
    {
      // Alone, so that other tests do not disturb the measurement.
      name: 'performance',
      use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
      testMatch: 'performance.spec.ts',
      dependencies: ['chromium']
    }
  ],
  webServer: [
    {
      command: 'node scripts/serve.mjs',
      url: 'http://localhost:4173',
      reuseExistingServer: false
    },
    {
      command: `"${bridge}"`,
      url: 'http://127.0.0.1:4174',
      reuseExistingServer: false
    }
  ]
});
