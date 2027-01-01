import type { unstable_RSCRouteConfig as RSCRouteConfig } from 'react-router';

export function routes(): RSCRouteConfig {
  return [
    {
      id: 'root',
      path: '',
      lazy: () => import('./root'),
      children: [
        { id: 'home', index: true, lazy: () => import('./index') },
        { id: 'articles', path: 'articles', lazy: () => import('./index') },
        { id: 'binaries', path: 'binaries', lazy: () => import('./binaries') },
        { id: 'editor', path: 'articles/:slug', lazy: () => import('./editor') },
        { id: 'history', path: 'articles/:slug/history/:commit', lazy: () => import('./history') },
        { id: 'auth', path: 'auth', lazy: () => import('./auth') },
        { id: 'auth-keys', path: 'auth/keys', lazy: () => import('./auth') },
        { id: 'not-found', path: '*', lazy: () => import('./not-found') },
      ],
    },
  ];
}
