import type { JSX } from 'react';
import { data, redirect } from 'react-router';
import { ErrorPage } from '../pages/ErrorPage';
import { IndexPage } from '../pages/IndexPage';
import { loadCmsPage, upstream } from '../server/upstream';
import type { Page } from '../types';

export async function loader({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const result = await loadCmsPage(request);
  if (result.kind === 'redirect') return redirect(result.location, result.status);
  return data(result.data, { status: result.status });
}

export async function action({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const url = new URL(request.url);
  const form = await request.formData();
  const body = new URLSearchParams();
  for (const [key, value] of form) {
    if (typeof value === 'string') body.append(key, value);
  }
  const headers = new Headers(request.headers);
  headers.set('content-type', 'application/x-www-form-urlencoded');
  headers.set('accept', 'application/json');
  const postRequest = new Request(url, { method: 'POST', headers, body: body.toString(), signal: request.signal });
  const response = await upstream(postRequest, url);
  const location = response.headers.get('location');
  if (location) {
    await response.body?.cancel();
    return redirect(location, response.status);
  }
  if (response.headers.get('content-type')?.includes('application/json')) {
    const payload = (await response.json()) as Page;
    return data(payload, { status: response.status });
  }
  return data({ kind: 'error', message: '操作を完了できませんでした。' } satisfies Page, { status: response.status });
}

export default function IndexRoute({ loaderData }: { loaderData: Page }): JSX.Element {
  if (loaderData.kind === 'index') {
    return (
      <>
        <title>記事 — CMS</title>
        <IndexPage articles={loaderData.articles} pending={loaderData.pending} />
      </>
    );
  }
  const message = loaderData.kind === 'error' ? loaderData.message : '記事一覧を読み込めませんでした。';
  return (
    <>
      <title>操作できませんでした — CMS</title>
      <ErrorPage message={message} />
    </>
  );
}
