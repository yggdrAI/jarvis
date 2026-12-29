import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig, type ProxyOptions } from 'vite'

// The browser only ever talks to this origin, so the API needs no CORS headers.
const proxy: Record<string, ProxyOptions> = {
  '/api': {
    target: process.env.JARVIS_API_URL ?? 'http://127.0.0.1:3000',
    configure(server) {
      // By default, if the API dies partway through a reply, the browser is
      // left waiting forever. Pass the disconnection on instead.
      server.on('proxyRes', (upstream, _request, response) => {
        upstream.on('close', () => {
          if (!upstream.complete) response.destroy()
        })
      })
    },
  },
}

// https://vite.dev/config/
export default defineConfig({
  plugins: [react(), tailwindcss()],
  // The API accepts requests from known origins only, so a silent switch to
  // another port would break it.
  server: { port: 5173, strictPort: true, proxy },
  preview: { port: 4173, strictPort: true, proxy },
})
