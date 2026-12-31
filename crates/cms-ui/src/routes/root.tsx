import { ColorSchemeScript } from '@mantine/core';
import '@mantine/core/styles.css';
import type { JSX, ReactNode } from 'react';
import { Outlet } from 'react-router';
import { ErrorPage } from '../pages/ErrorPage';
import { Providers } from '../providers';
import '../style.css';

export function Layout({ children }: { children: ReactNode }): JSX.Element {
  return (
    <html lang="ja" suppressHydrationWarning>
      <head>
        <meta charSet="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <title>Blog CMS</title>
        <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
        <ColorSchemeScript defaultColorScheme="auto" />
      </head>
      <body>
        <Providers>{children}</Providers>
      </body>
    </html>
  );
}

export default function Root(): JSX.Element {
  return <Outlet />;
}

export function ErrorBoundary(): JSX.Element {
  return <ErrorPage message="ページの表示中にエラーが発生しました。" />;
}
