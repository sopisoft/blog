import { formatDate, parseDate, renderCalendar, shiftDate, shiftMonths } from './calendar';

let dialogCounter = 0;

function focusableIn(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>('button:not([disabled]), select:not([disabled])')).filter(
    (el) => el.tabIndex >= 0
  );
}

export class BlogDatePicker extends HTMLElement {
  private abort: AbortController | null = null;
  private dialog: HTMLElement | null = null;

  connectedCallback(): void {
    this.abort?.abort();
    this.abort = new AbortController();
    const { signal } = this.abort;

    this.addEventListener('click', (event) => this.onClick(event), { signal });
    this.addEventListener('change', (event) => this.onChange(event), { signal });
    this.addEventListener('keydown', (event) => this.onKeyDown(event), { signal });
    document.addEventListener(
      'click',
      (event: MouseEvent) => {
        if (!this.dialog) return;
        if (!event.composedPath().includes(this)) {
          this.close(false);
        }
      },
      { signal }
    );
  }

  disconnectedCallback(): void {
    this.close(false);
    this.abort?.abort();
    this.abort = null;
  }

  private get input(): HTMLInputElement | null {
    return this.querySelector<HTMLInputElement>('input');
  }

  private get toggleButton(): HTMLButtonElement | null {
    return this.querySelector<HTMLButtonElement>('[data-dp-toggle]');
  }

  private open(): void {
    const input = this.input;
    const toggle = this.toggleButton;
    if (!input || !toggle) return;

    for (const other of document.querySelectorAll<BlogDatePicker>('blog-date-picker')) {
      if (other !== this) other.close(false);
    }

    const pop = document.createElement('div');
    pop.id = `dp-dialog-${++dialogCounter}`;
    pop.className = 'dp-popover';
    pop.setAttribute('role', 'dialog');
    pop.setAttribute('aria-modal', 'true');
    pop.setAttribute('aria-labelledby', `${pop.id}-title`);
    this.append(pop);
    this.dialog = pop;

    toggle.setAttribute('aria-expanded', 'true');
    toggle.setAttribute('aria-controls', pop.id);

    const parsed = parseDate(input.value);
    const now = new Date();
    renderCalendar(
      pop,
      input.value,
      parsed?.year ?? now.getFullYear(),
      parsed?.month ?? now.getMonth(),
      parsed?.day ?? now.getDate()
    );
    this.focusActiveDay();
  }

  close(restoreFocus: boolean): void {
    if (!this.dialog) return;
    this.dialog.remove();
    this.dialog = null;
    const toggle = this.toggleButton;
    if (toggle) {
      toggle.setAttribute('aria-expanded', 'false');
      toggle.removeAttribute('aria-controls');
      if (restoreFocus) toggle.focus();
    }
  }

  private focusActiveDay(): void {
    this.dialog?.querySelector<HTMLButtonElement>('.dp-day[tabindex="0"]')?.focus();
  }

  private setDateValue(value: string): void {
    const input = this.input;
    if (!input) return;
    input.value = value;
    input.dispatchEvent(new Event('input', { bubbles: true }));
  }

  private onClick(event: MouseEvent): void {
    const target = event.target;
    if (!(target instanceof Element)) return;

    if (target.closest('[data-dp-toggle]')) {
      event.preventDefault();
      event.stopPropagation();
      if (this.dialog) {
        this.close(true);
      } else {
        this.open();
      }
      return;
    }

    const pop = this.dialog;
    const input = this.input;
    if (!pop || !input || !pop.contains(target)) return;

    const nav = target.closest<HTMLButtonElement>('[data-dp-nav]')?.dataset.dpNav;
    if (nav) {
      const next = shiftMonths(
        Number(pop.dataset.year),
        Number(pop.dataset.month),
        Number(pop.dataset.activeDay ?? 1),
        Number(nav)
      );
      renderCalendar(pop, input.value, next.year, next.month, next.day);
      pop.querySelector<HTMLButtonElement>(`[data-dp-nav="${nav}"]`)?.focus();
      return;
    }

    const dayValue = target.closest<HTMLButtonElement>('[data-dp-value]')?.dataset.dpValue;
    if (dayValue) {
      this.setDateValue(dayValue);
      this.close(true);
      return;
    }

    const action = target.closest<HTMLButtonElement>('[data-dp-action]')?.dataset.dpAction;
    if (action === 'clear') {
      this.setDateValue('');
      this.close(true);
    } else if (action === 'today') {
      const now = new Date();
      this.setDateValue(formatDate(now.getFullYear(), now.getMonth(), now.getDate()));
      this.close(true);
    }
  }

  private onChange(event: Event): void {
    const target = event.target;
    const pop = this.dialog;
    const input = this.input;
    if (!(target instanceof HTMLSelectElement) || !target.dataset.dpPart || !pop || !input) return;
    const part = target.dataset.dpPart;
    const year = Number(pop.querySelector<HTMLSelectElement>('[data-dp-part="year"]')?.value ?? pop.dataset.year);
    const month = Number(pop.querySelector<HTMLSelectElement>('[data-dp-part="month"]')?.value ?? pop.dataset.month);
    renderCalendar(pop, input.value, year, month, Number(pop.dataset.activeDay ?? 1));
    pop.querySelector<HTMLSelectElement>(`[data-dp-part="${part}"]`)?.focus();
  }

  private onKeyDown(event: KeyboardEvent): void {
    const pop = this.dialog;
    if (!pop) return;

    if (event.key === 'Escape') {
      event.preventDefault();
      this.close(true);
      return;
    }

    if (event.key === 'Tab') {
      const items = focusableIn(pop);
      if (items.length === 0) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
      return;
    }

    if (!(event.target instanceof HTMLButtonElement) || !event.target.classList.contains('dp-day')) {
      return;
    }

    const input = this.input;
    if (!input) return;

    const year = Number(pop.dataset.year);
    const month = Number(pop.dataset.month);
    const day = Number(event.target.dataset.dpDay ?? 1);
    const weekday = new Date(year, month, day).getDay();

    let next: { year: number; month: number; day: number } | null = null;
    switch (event.key) {
      case 'ArrowRight':
        next = shiftDate(year, month, day, 1);
        break;
      case 'ArrowLeft':
        next = shiftDate(year, month, day, -1);
        break;
      case 'ArrowDown':
        next = shiftDate(year, month, day, 7);
        break;
      case 'ArrowUp':
        next = shiftDate(year, month, day, -7);
        break;
      case 'Home':
        next = shiftDate(year, month, day, -weekday);
        break;
      case 'End':
        next = shiftDate(year, month, day, 6 - weekday);
        break;
      case 'PageUp':
        next = shiftMonths(year, month, day, event.shiftKey ? -12 : -1);
        break;
      case 'PageDown':
        next = shiftMonths(year, month, day, event.shiftKey ? 12 : 1);
        break;
      default:
        return;
    }

    event.preventDefault();
    renderCalendar(pop, input.value, next.year, next.month, next.day);
    this.focusActiveDay();
  }
}
