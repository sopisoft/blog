import type { JSX } from 'react';
import { data, redirect } from 'react-router';
import { AuthPage } from '../pages/AuthPage';
import { ErrorPage } from '../pages/ErrorPage';
import { loadCmsPage } from '../server/upstream';
import type { Page } from '../types';

export async function loader({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const result = await loadCmsPage(request);
  if (result.kind === 'redirect') return redirect(result.location, result.status);
  return data(result.data, { status: result.status });
}

export default function AuthRoute({ loaderData }: { loaderData: Page }): JSX.Element {
  if (loaderData.kind === 'auth') {
    return (
      <>
        <title>{`${loaderData.title} — CMS`}</title>
        <AuthPage data={loaderData} />
      </>
    );
  }
  const message = loaderData.kind === 'error' ? loaderData.message : '認証画面を読み込めませんでした。';
  return (
    <>
      <title>操作できませんでした — CMS</title>
      <ErrorPage message={message} />
    </>
  );
}
