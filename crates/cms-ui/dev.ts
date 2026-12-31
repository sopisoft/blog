import { createServer } from 'vite';
import { attachLspProxy } from './ws-proxy.ts';

// Guard against react-router RSC TransformStream enqueue after client abort.
process.on('uncaughtException', (error: NodeJS.ErrnoException) => {
  if (error.code === 'ERR_INVALID_STATE' && error.message.includes('Unable to enqueue')) {
    return;
  }
  console.error(error);
  process.exit(1);
});

const server = await createServer({
  server: {
    host: process.env.CMS_UI_IP ?? '127.0.0.1',
    port: Number(process.env.CMS_PORT ?? 3001),
    strictPort: true,
  },
});
attachLspProxy(server.httpServer);
await server.listen();
server.printUrls();
