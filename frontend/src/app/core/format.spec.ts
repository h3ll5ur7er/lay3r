import { describe, expect, it } from 'vitest';

import { ago, clockAfter, duration, greeting, printingHeadline } from './format';

describe('format', () => {
  it('formats durations for humans', () => {
    expect(duration(5160)).toBe('1 h 26 m');
    expect(duration(2280)).toBe('38 m');
    expect(duration(45)).toBe('45 s');
    expect(duration(-3)).toBe('0 s');
  });

  it('gives the clock time when a print will be done', () => {
    expect(clockAfter(new Date(2026, 10, 29, 20, 14), 5160)).toBe('21:40');
  });

  it('says how long ago something happened', () => {
    expect(ago(1_000_000, 1_000_000 - 12 * 60_000)).toBe('12 min ago');
    expect(ago(1_000_000, 999_990)).toBe('just now');
  });

  it('greets by time of day and counts printers in words', () => {
    expect(greeting(new Date(2026, 0, 1, 20, 0))).toBe('Good evening.');
    expect(printingHeadline(2)).toBe('Two printing.');
    expect(printingHeadline(0)).toBe('All quiet.');
  });
});
