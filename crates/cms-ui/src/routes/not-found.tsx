import type { JSX } from 'react';
import { ErrorPage } from '../pages/ErrorPage';

export default function NotFoundRoute(): JSX.Element {
  return (
    <>
      <title>見つかりません — CMS</title>
      <ErrorPage message="ページが見つかりません。" />
    </>
  );
}
