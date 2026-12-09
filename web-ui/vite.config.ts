import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// https://vite.dev/config/
export default defineConfig({
  plugins: [vue()],
  // Served by kungfu at /ui
  base: '/ui/',
  server: {
    // `npm run dev`: talk to a local `kungfu serve` without CORS
    proxy: {
      '/v1': 'http://localhost:8400',
      '/health': 'http://localhost:8400',
    },
  },
  build: {
    chunkSizeWarningLimit: 1024,
  },
})
