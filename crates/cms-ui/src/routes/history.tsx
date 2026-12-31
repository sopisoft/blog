import type { JSX } from 'react';
import { data, redirect } from 'react-router';
import { ErrorPage } from '../pages/ErrorPage';
import { HistoryPage } from '../pages/HistoryPage';
import { loadCmsPage } from '../server/upstream';
import type { Page } from '../types';

export async function loader({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const result = await loadCmsPage(request);
  if (result.kind === 'redirect') return redirect(result.location, result.status);
  return data(result.data, { status: result.status });
}

export default function HistoryRoute({ loaderData }: { loaderData: Page }): JSX.Element {
  if (loaderData.kind === 'history') {
    return (
      <>
        <title>{`${loaderData.title} — CMS`}</title>
        <HistoryPage {...loaderData} />
      </>
    );
  }
  const message = loaderData.kind === 'error' ? loaderData.message : '履歴を読み込めませんでした。';
  return (
    <>
      <title>操作できませんでした — CMS</title>
      <ErrorPage message={message} />
    </>
  );
}
