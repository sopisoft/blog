import type { JSX } from 'react';
import { data, redirect } from 'react-router';
import { Editor } from '../editor/Editor';
import { ConflictPage } from '../pages/ConflictPage';
import { ErrorPage } from '../pages/ErrorPage';
import { loadCmsPage } from '../server/upstream';
import type { Page } from '../types';

export async function loader({ request }: { request: Request }): Promise<ReturnType<typeof data<Page>> | Response> {
  const result = await loadCmsPage(request);
  if (result.kind === 'redirect') return redirect(result.location, result.status);
  return data(result.data, { status: result.status });
}

export default function EditorRoute({ loaderData }: { loaderData: Page }): JSX.Element {
  if (loaderData.kind === 'editor') {
    return (
      <>
        <title>{`${loaderData.title} — CMS`}</title>
        <Editor initial={loaderData} />
      </>
    );
  }
  if (loaderData.kind === 'conflict') {
    return (
      <>
        <title>{`${loaderData.title} — CMS`}</title>
        <ConflictPage {...loaderData} />
      </>
    );
  }
  const message = loaderData.kind === 'error' ? loaderData.message : '記事を読み込めませんでした。';
  return (
    <>
      <title>操作できませんでした — CMS</title>
      <ErrorPage message={message} />
    </>
  );
}
