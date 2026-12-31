import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  workers: 1,
  timeout: 45_000,
  reporter: [['list'], ['html', { open: 'never', outputFolder: '/tmp/blog-playwright-report' }]],
  use: {
    ...devices['Desktop Chrome'],
    screenshot: 'off',
    video: 'off',
    trace: 'off',
    actionTimeout: 10_000,
    navigationTimeout: 15_000,
  },
});
