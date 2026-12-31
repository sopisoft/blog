'use client';

import {
  ActionIcon,
  Anchor,
  AppShell,
  Container,
  createTheme,
  Group,
  MantineProvider,
  Progress,
  Text,
  Tooltip,
  useComputedColorScheme,
  useMantineColorScheme,
} from '@mantine/core';
import BookOpen from 'lucide-react/icons/book-open';
import Moon from 'lucide-react/icons/moon';
import Sun from 'lucide-react/icons/sun';
import type { JSX, ReactNode } from 'react';
import { Link, useLocation, useNavigation } from 'react-router';
import { ConfirmProvider } from './components/ConfirmProvider';

const theme = createTheme({
  primaryColor: 'indigo',
  defaultRadius: 'md',
  fontFamily: 'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
  fontFamilyMonospace: 'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace',
});

function ColorSchemeToggle(): JSX.Element {
  const { setColorScheme } = useMantineColorScheme();
  const computed = useComputedColorScheme('light', { getInitialValueInEffect: true });
  const next = computed === 'dark' ? 'light' : 'dark';
  return (
    <Tooltip label={computed === 'dark' ? 'ライトモードに切替' : 'ダークモードに切替'}>
      <ActionIcon
        variant="subtle"
        color="gray"
        size="md"
        aria-label="テーマを切り替え"
        onClick={() => setColorScheme(next)}
      >
        {computed === 'dark' ? <Sun size={18} /> : <Moon size={18} />}
      </ActionIcon>
    </Tooltip>
  );
}

export function Providers({ children }: { children: ReactNode }): JSX.Element {
  const { pathname } = useLocation();
  const navigation = useNavigation();
  const navigating = navigation.state !== 'idle';
  const wide = /^\/articles\/[-a-z0-9]+$/.test(pathname);

  return (
    <MantineProvider theme={theme} defaultColorScheme="auto">
      <ConfirmProvider>
        <AppShell header={{ height: 48 }} padding={wide ? 0 : 'md'}>
          <AppShell.Header>
            <Group h="100%" px="md" justify="space-between">
              <Anchor component={Link} to="/" underline="never" c="var(--mantine-color-text)">
                <Group gap="xs">
                  <BookOpen size={18} />
                  <Text fw={700} size="sm">
                    Blog CMS
                  </Text>
                </Group>
              </Anchor>
              <ColorSchemeToggle />
            </Group>
            {navigating && (
              <Progress
                value={100}
                animated
                size={2}
                radius={0}
                aria-label="ページを読み込み中"
                style={{ position: 'absolute', bottom: 0, left: 0, right: 0 }}
              />
            )}
          </AppShell.Header>
          <AppShell.Main className={wide ? 'cms-main-ide' : 'cms-main-page'}>
            {wide ? (
              children
            ) : (
              <Container size="md" py="lg">
                {children}
              </Container>
            )}
          </AppShell.Main>
        </AppShell>
      </ConfirmProvider>
    </MantineProvider>
  );
}
