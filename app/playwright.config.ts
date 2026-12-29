import { defineConfig, devices } from '@playwright/test'

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  timeout: 20_000,
  workers: 3,
  reporter: 'list',
  use: { baseURL: 'http://localhost:5319/app/', locale: 'fr-FR', launchOptions: { executablePath: process.env.PLAYWRIGHT_CHROMIUM } },
  webServer: { command: 'pnpm vite preview --mode web --port 5319 --strictPort', url: 'http://localhost:5319/app/', reuseExistingServer: !process.env.CI },
  projects: [
    { name: 'ordinateur', use: { ...devices['Desktop Chrome'] } },
    { name: 'telephone', use: { ...devices['Pixel 7'] } },
  ],
})
