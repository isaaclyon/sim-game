import { defineConfig } from 'vite';

export default defineConfig({
  worker: { format: 'es' },
  // Lets a tailnet machine open the dev server through `tailscale serve`.
  server: { allowedHosts: ['.ts.net'] },
});
