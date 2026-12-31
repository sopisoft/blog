export function statusColor(status: string): string {
  switch (status) {
    case '公開済み':
      return 'teal';
    case '未公開の変更あり':
      return 'yellow';
    case '公開の反映待ち':
    case '非公開の反映待ち':
      return 'orange';
    default:
      return 'gray';
  }
}
