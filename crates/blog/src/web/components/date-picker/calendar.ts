export type ParsedDate = {
  year: number;
  month: number;
  day: number;
};

const WEEKDAYS: readonly [short: string, full: string][] = [
  ['日', '日曜日'],
  ['月', '月曜日'],
  ['火', '火曜日'],
  ['水', '水曜日'],
  ['木', '木曜日'],
  ['金', '金曜日'],
  ['土', '土曜日'],
];

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function srOnly(text: string, id?: string): HTMLSpanElement {
  const span = document.createElement('span');
  span.className = 'sr-only';
  if (id) span.id = id;
  span.textContent = text;
  return span;
}

function visualText(text: string): HTMLSpanElement {
  const span = document.createElement('span');
  span.setAttribute('aria-hidden', 'true');
  span.textContent = text;
  return span;
}

export function formatDate(year: number, month: number, day: number): string {
  return `${year}-${pad2(month + 1)}-${pad2(day)}`;
}

export function parseDate(value: string): ParsedDate | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]) - 1;
  const day = Number(match[3]);
  const date = new Date(year, month, day);
  if (date.getFullYear() !== year || date.getMonth() !== month || date.getDate() !== day) {
    return null;
  }
  return { year, month, day };
}

export function shiftDate(year: number, month: number, day: number, deltaDays: number): ParsedDate {
  const next = new Date(year, month, day + deltaDays);
  return { year: next.getFullYear(), month: next.getMonth(), day: next.getDate() };
}

export function shiftMonths(year: number, month: number, day: number, deltaMonths: number): ParsedDate {
  const targetMonth = new Date(year, month + deltaMonths, 1);
  const maxDay = new Date(targetMonth.getFullYear(), targetMonth.getMonth() + 1, 0).getDate();
  return {
    year: targetMonth.getFullYear(),
    month: targetMonth.getMonth(),
    day: Math.min(day, maxDay),
  };
}

export function renderCalendar(
  pop: HTMLElement,
  selectedValue: string,
  year: number,
  month: number,
  activeDay: number
): void {
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const clampedActive = Math.max(1, Math.min(activeDay, daysInMonth));
  pop.dataset.year = String(year);
  pop.dataset.month = String(month);
  pop.dataset.activeDay = String(clampedActive);

  const selected = parseDate(selectedValue);
  const now = new Date();
  const todayStr = formatDate(now.getFullYear(), now.getMonth(), now.getDate());
  const minYear = Math.min(2020, year - 5);
  const maxYear = Math.max(now.getFullYear() + 2, year + 5);

  const dialogTitle = srOnly('日付を選択', `${pop.id}-title`);
  const gridLabelId = `${pop.id}-month`;
  const live = document.createElement('div');
  live.id = gridLabelId;
  live.className = 'sr-only';
  live.setAttribute('aria-live', 'polite');
  live.setAttribute('aria-atomic', 'true');
  live.textContent = `${year}年${month + 1}月`;

  const head = document.createElement('div');
  head.className = 'dp-head';

  const prev = document.createElement('button');
  prev.type = 'button';
  prev.className = 'btn btn-secondary btn-sm dp-nav';
  prev.dataset.dpNav = '-1';
  prev.append(visualText('‹'), srOnly('前の月'));

  const selectors = document.createElement('div');
  selectors.className = 'dp-selectors';

  const yearLabel = document.createElement('label');
  const yearSelect = document.createElement('select');
  yearSelect.className = 'control dp-select';
  yearSelect.dataset.dpPart = 'year';
  for (let y = minYear; y <= maxYear; y++) {
    const opt = document.createElement('option');
    opt.value = String(y);
    opt.textContent = `${y}年`;
    opt.selected = y === year;
    yearSelect.append(opt);
  }
  yearLabel.append(srOnly('年'), yearSelect);

  const monthLabel = document.createElement('label');
  const monthSelect = document.createElement('select');
  monthSelect.className = 'control dp-select';
  monthSelect.dataset.dpPart = 'month';
  for (let m = 0; m < 12; m++) {
    const opt = document.createElement('option');
    opt.value = String(m);
    opt.textContent = `${m + 1}月`;
    opt.selected = m === month;
    monthSelect.append(opt);
  }
  monthLabel.append(srOnly('月'), monthSelect);
  selectors.append(yearLabel, monthLabel);

  const next = document.createElement('button');
  next.type = 'button';
  next.className = 'btn btn-secondary btn-sm dp-nav';
  next.dataset.dpNav = '1';
  next.append(visualText('›'), srOnly('次の月'));

  head.append(prev, selectors, next);

  const grid = document.createElement('div');
  grid.className = 'dp-grid';
  grid.setAttribute('role', 'grid');
  grid.setAttribute('aria-labelledby', gridLabelId);

  const headerRow = document.createElement('div');
  headerRow.className = 'dp-row';
  headerRow.setAttribute('role', 'row');
  for (const [shortLabel, fullLabel] of WEEKDAYS) {
    const col = document.createElement('span');
    col.className = 'dp-weekday';
    col.setAttribute('role', 'columnheader');
    col.append(visualText(shortLabel), srOnly(fullLabel));
    headerRow.append(col);
  }
  grid.append(headerRow);

  const firstWeekday = new Date(year, month, 1).getDay();
  const totalCells = Math.ceil((firstWeekday + daysInMonth) / 7) * 7;

  for (let offset = 0; offset < totalCells; offset += 7) {
    const row = document.createElement('div');
    row.className = 'dp-row';
    row.setAttribute('role', 'row');

    for (let col = 0; col < 7; col++) {
      const day = offset + col - firstWeekday + 1;
      const cell = document.createElement('span');
      cell.className = 'dp-cell';
      cell.setAttribute('role', 'gridcell');

      if (day < 1 || day > daysInMonth) {
        cell.setAttribute('aria-disabled', 'true');
        row.append(cell);
        continue;
      }

      const value = formatDate(year, month, day);
      const isSelected = Boolean(
        selected && selected.year === year && selected.month === month && selected.day === day
      );
      if (isSelected) cell.setAttribute('aria-selected', 'true');

      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'btn btn-ghost dp-day';
      btn.dataset.dpValue = value;
      btn.dataset.dpDay = String(day);
      btn.tabIndex = day === clampedActive ? 0 : -1;
      btn.append(visualText(String(day)), srOnly(`${year}年${month + 1}月${day}日（${WEEKDAYS[col][0]}）`));
      if (value === todayStr) {
        btn.classList.add('dp-day-today');
        btn.setAttribute('aria-current', 'date');
      }
      if (isSelected) btn.classList.add('dp-day-selected');
      cell.append(btn);
      row.append(cell);
    }
    grid.append(row);
  }

  const foot = document.createElement('div');
  foot.className = 'dp-foot';

  const clearBtn = document.createElement('button');
  clearBtn.type = 'button';
  clearBtn.className = 'btn btn-secondary btn-sm dp-action';
  clearBtn.dataset.dpAction = 'clear';
  clearBtn.textContent = '消去';

  const todayBtn = document.createElement('button');
  todayBtn.type = 'button';
  todayBtn.className = 'btn btn-secondary btn-sm dp-action';
  todayBtn.dataset.dpAction = 'today';
  todayBtn.textContent = '今日';

  foot.append(clearBtn, todayBtn);
  pop.replaceChildren(dialogTitle, live, head, grid, foot);
}
