'use client';

import { Alert, Button, Stack } from '@mantine/core';
import AlertTriangle from 'lucide-react/icons/alert-triangle';
import type { JSX } from 'react';
import { Link } from 'react-router';

export function ErrorPage({ message }: { message: string }): JSX.Element {
  return (
    <Stack gap="md">
      <Alert color="red" icon={<AlertTriangle size={18} />} title="操作できませんでした">
        {message}
      </Alert>
      <Button component={Link} to="/" variant="default" w="fit-content">
        記事一覧に戻る
      </Button>
    </Stack>
  );
}
