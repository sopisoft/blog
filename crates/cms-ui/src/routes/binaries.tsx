import type { JSX } from 'react';
import { data, redirect } from 'react-router';
import { BinariesPage } from '../pages/binaries/BinariesPage';
import { ErrorPage } from '../pages/ErrorPage';
import { loadCmsPage } from '../server/upstream';
import type { Page } from '../types';

export async function loader({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const result = await loadCmsPage(request);
  if (result.kind === 'redirect') return redirect(result.location, result.status);
  return data(result.data, { status: result.status });
}

export default function BinariesRoute({ loaderData }: { loaderData: Page }): JSX.Element {
  if (loaderData.kind === 'binaries') {
    return (
      <>
        <title>バイナリ一覧 — CMS</title>
        <BinariesPage items={loaderData.items} />
      </>
    );
  }
  const message = loaderData.kind === 'error' ? loaderData.message : 'バイナリ一覧を読み込めませんでした。';
  return (
    <>
      <title>操作できませんでした — CMS</title>
      <ErrorPage message={message} />
    </>
  );
}
