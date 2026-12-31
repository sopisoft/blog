'use client';

import { TextInput } from '@mantine/core';
import { type JSX, type KeyboardEvent, useEffect, useRef, useState } from 'react';

export function InlineInput({
  initialValue,
  placeholder,
  ariaLabel,
  onCommit,
  onCancel,
}: {
  initialValue: string;
  placeholder?: string;
  ariaLabel: string;
  onCommit: (value: string) => void;
  onCancel: () => void;
}): JSX.Element {
  const [text, setText] = useState(initialValue);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>): void {
    event.stopPropagation();
    if (event.key === 'Enter') {
      event.preventDefault();
      const trimmed = text.trim();
      if (trimmed) onCommit(trimmed);
      else onCancel();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      onCancel();
    }
  }

  return (
    <TextInput
      ref={inputRef}
      size="xs"
      aria-label={ariaLabel}
      placeholder={placeholder}
      value={text}
      onChange={(event) => setText(event.currentTarget.value)}
      onKeyDown={handleKeyDown}
      onBlur={() => {
        const trimmed = text.trim();
        if (trimmed && trimmed !== initialValue) onCommit(trimmed);
        else onCancel();
      }}
      spellCheck={false}
      style={{ flex: 1 }}
      styles={{ input: { height: 26, minHeight: 26, fontSize: 12 } }}
    />
  );
}
