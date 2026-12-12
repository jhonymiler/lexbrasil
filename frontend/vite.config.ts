import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// BASE_PATH: "/" (Vercel, domínio próprio) ou "/lexbrasil/" (GitHub Pages de projeto).
// O modo demo lê o snapshot sintético de demo/, separado do snapshot de produção em public/.
export default defineConfig(({ mode }) => ({
  base: process.env.BASE_PATH ?? '/',
  publicDir: mode === 'demo' ? 'demo' : 'public',
  plugins: [react()],
  test: { include: ['tests/**/*.test.ts'] },
}))
