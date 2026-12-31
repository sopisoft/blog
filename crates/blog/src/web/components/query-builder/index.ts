import { buildQueryString, hydrateQueryString, normalizeTag, splitTerms, type TagGroup } from './query';

function renderChip(name: string, group: TagGroup): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = group === 'not' ? 'chip chip-exclude qb-chip' : 'chip chip-active qb-chip';
  button.dataset.tag = name;
  button.dataset.tagGroup = group;
  button.textContent = `${group === 'not' ? '-' : ''}#${name} ×`;
  return button;
}

export class BlogQueryBuilder extends HTMLElement {
  private abort: AbortController | null = null;
  private hydrated = false;

  connectedCallback(): void {
    this.abort?.abort();
    this.abort = new AbortController();
    const { signal } = this.abort;

    const details = this.closest<HTMLDetailsElement>('details');
    if (details) {
      if (details.open) this.hydrateFromInput();
      details.addEventListener(
        'toggle',
        () => {
          if (details.open) this.hydrateFromInput();
        },
        { signal }
      );
    }

    this.addEventListener('input', (event) => this.onFieldChange(event), { signal });
    this.addEventListener('change', (event) => this.onFieldChange(event), { signal });
    this.addEventListener('click', (event) => this.onClick(event), { signal });
    this.addEventListener('keydown', (event) => this.onKeyDown(event), { signal });
  }

  disconnectedCallback(): void {
    this.abort?.abort();
    this.abort = null;
  }

  private getGroupTags(group: TagGroup): string[] {
    const names: string[] = [];
    const pushUnique = (raw: string): void => {
      const clean = normalizeTag(raw);
      if (clean && !names.some((t) => t.toLowerCase() === clean.toLowerCase())) {
        names.push(clean);
      }
    };
    const list = this.querySelector<HTMLElement>(`.qb-tags[data-tag-group="${group}"]`);
    if (list) {
      for (const chip of list.querySelectorAll<HTMLButtonElement>('.qb-chip')) {
        if (chip.dataset.tag) pushUnique(chip.dataset.tag);
      }
    }
    const input = this.querySelector<HTMLInputElement>(`[data-qb-tag-input="${group}"]`);
    if (input?.value.trim()) {
      for (const part of splitTerms(input.value)) {
        pushUnique(part);
      }
    }
    return names;
  }

  private addTag(name: string, group: TagGroup): void {
    const clean = normalizeTag(name);
    if (!clean) return;
    const list = this.querySelector<HTMLElement>(`.qb-tags[data-tag-group="${group}"]`);
    if (!list) return;
    for (const existing of list.querySelectorAll<HTMLButtonElement>('.qb-chip')) {
      if (existing.dataset.tag?.toLowerCase() === clean.toLowerCase()) {
        existing.remove();
      }
    }
    list.append(renderChip(clean, group));
  }

  private commitTagInput(group: TagGroup): void {
    const input = this.querySelector<HTMLInputElement>(`[data-qb-tag-input="${group}"]`);
    if (!input) return;
    for (const part of splitTerms(input.value)) {
      this.addTag(part, group);
    }
    input.value = '';
    this.syncToInput();
  }

  private syncToInput(): void {
    const form = this.closest<HTMLFormElement>('form.search-form');
    const input = form?.querySelector<HTMLInputElement>('input[name="q"]');
    if (!input) return;
    const val = (selector: string): string => this.querySelector<HTMLInputElement>(selector)?.value.trim() ?? '';
    input.value = buildQueryString({
      all: val('[data-qb="all"]'),
      phrase: val('[data-qb="phrase"]'),
      any: val('[data-qb="any"]'),
      not: val('[data-qb="not"]'),
      tags: {
        all: this.getGroupTags('all'),
        any: this.getGroupTags('any'),
        not: this.getGroupTags('not'),
      },
      since: val('[data-qb="since"]'),
      until: val('[data-qb="until"]'),
    });
  }

  private hydrateFromInput(): void {
    if (this.hydrated) return;
    this.hydrated = true;
    const form = this.closest<HTMLFormElement>('form.search-form');
    const raw = form?.querySelector<HTMLInputElement>('input[name="q"]')?.value.trim() ?? '';
    if (!raw) return;

    const parsed = hydrateQueryString(raw);
    const sinceInput = this.querySelector<HTMLInputElement>('[data-qb="since"]');
    const untilInput = this.querySelector<HTMLInputElement>('[data-qb="until"]');
    if (parsed.since && sinceInput) sinceInput.value = parsed.since;
    if (parsed.until && untilInput) untilInput.value = parsed.until;
    for (const group of ['all', 'any', 'not'] as const) {
      for (const tag of parsed.tags[group]) {
        this.addTag(tag, group);
      }
    }
  }

  private onFieldChange(event: Event): void {
    const target = event.target;
    if (!(target instanceof Element) || target.closest('.dp-popover')) return;
    this.syncToInput();
  }

  private onClick(event: MouseEvent): void {
    const target = event.target;
    if (!(target instanceof Element)) return;

    const chip = target.closest<HTMLButtonElement>('.qb-chip');
    if (chip) {
      chip.remove();
      this.syncToInput();
      return;
    }

    const addGroup = target.closest<HTMLButtonElement>('[data-qb-add-tag]')?.dataset.qbAddTag as TagGroup | undefined;
    if (addGroup) {
      this.commitTagInput(addGroup);
      this.querySelector<HTMLInputElement>(`[data-qb-tag-input="${addGroup}"]`)?.focus();
      return;
    }

    const action = target.closest<HTMLButtonElement>('[data-qb-action]')?.dataset.qbAction;
    if (action === 'reset') {
      for (const el of this.querySelectorAll<HTMLInputElement>('input')) {
        el.value = '';
      }
      for (const list of this.querySelectorAll<HTMLElement>('.qb-tags')) {
        list.replaceChildren();
      }
      this.syncToInput();
    }
  }

  private onKeyDown(event: KeyboardEvent): void {
    if (event.key !== 'Enter') return;
    const target = event.target;
    if (!(target instanceof HTMLInputElement)) return;
    const group = target.dataset.qbTagInput as TagGroup | undefined;
    if (!group || !target.value.trim()) return;
    event.preventDefault();
    this.commitTagInput(group);
  }
}
