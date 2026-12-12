import { defineConfig, devices } from '@playwright/test'

// Testa o dist/ já construído, servido sem fallback SPA sob BASE_PATH (Q15).
const base = process.env.BASE_PATH ?? '/'
const port = Number(process.env.PORT ?? 4173)

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  reporter: process.env.CI ? 'github' : 'list',
  use: { baseURL: `http://localhost:${port}${base}`, trace: 'retain-on-failure' },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } },
    { name: 'mobile', use: { ...devices['Desktop Chrome'], viewport: { width: 390, height: 844 } } },
  ],
  webServer: { command: 'node scripts/serve.mjs', url: `http://localhost:${port}${base}`, reuseExistingServer: false, env: { BASE_PATH: base, PORT: String(port) } },
})
