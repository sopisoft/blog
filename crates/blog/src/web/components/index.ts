import { BlogDatePicker } from './date-picker';
import { registerBlogEmbed } from './embed';
import { BlogQueryBuilder } from './query-builder';
import { BlogThemeToggle } from './theme-toggle';

export function registerComponents(): void {
  registerBlogEmbed();
  if (!customElements.get('blog-theme-toggle')) {
    customElements.define('blog-theme-toggle', BlogThemeToggle);
  }
  if (!customElements.get('blog-date-picker')) {
    customElements.define('blog-date-picker', BlogDatePicker);
  }
  if (!customElements.get('blog-query-builder')) {
    customElements.define('blog-query-builder', BlogQueryBuilder);
  }
}
