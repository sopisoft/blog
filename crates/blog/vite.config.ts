import { defineConfig } from 'vite';

export default defineConfig(({ mode }) => {
  if (mode === 'embeds') {
    return {
      build: {
        emptyOutDir: false,
        rolldownOptions: {
          input: 'src/web/embeds.ts',
          output: {
            format: 'iife',
            entryFileNames: 'embeds.js',
          },
        },
      },
    };
  }
  return {
    build: {
      rolldownOptions: {
        input: {
          styles: 'src/web/styles.css',
          navigation: 'src/web/navigation.ts',
        },
        output: {
          entryFileNames: '[name].js',
          assetFileNames: '[name][extname]',
        },
      },
    },
  };
});
