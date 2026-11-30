import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';

import { SimulatedFleet } from './simulated-fleet';

describe('SimulatedFleet', () => {
  let fleet: SimulatedFleet;
  beforeEach(() => {
    TestBed.configureTestingModule({ providers: [SimulatedFleet] });
    fleet = TestBed.inject(SimulatedFleet);
  });

  const printer = (id: string) => fleet.printers().find((p) => p.id === id)!;

  it('starts with the four printers of the workshop', () => {
    expect(fleet.printers().map((p) => p.readiness)).toEqual(['printing', 'printing', 'awaiting-bed-clear', 'ready']);
  });

  it('advances running jobs and counts down the remaining time', () => {
    const before = printer('x1c').job!;
    fleet.tick(10, Date.now());
    const after = printer('x1c').job!;
    expect(after.progress).toBeGreaterThan(before.progress);
    expect(after.remainingSeconds).toBe(before.remainingSeconds - 300);
  });

  it('a finished job waits for the bed to be cleared (ADR-007), and asks for attention', () => {
    fleet.tick(10_000, Date.now());
    expect(printer('x1c').readiness).toBe('awaiting-bed-clear');
    expect(fleet.attention().some((a) => a.kind === 'bed-clear' && a.printerId === 'x1c')).toBe(true);
  });

  it('bed clear + start next takes the queued job for that printer', () => {
    fleet.confirmBedClear('a1', true);
    expect(printer('a1').readiness).toBe('printing');
    expect(printer('a1').job?.name).toBe('Cable clip ×6');
    expect(fleet.queue().some((q) => q.id === 'q-clip')).toBe(false);
  });

  it('bed clear without a next job makes the printer ready', () => {
    fleet.confirmBedClear('a1', false);
    expect(printer('a1').readiness).toBe('ready');
  });

  it('pause and resume only apply to printing printers', () => {
    fleet.pause('x1c');
    expect(printer('x1c').readiness).toBe('paused');
    fleet.pause('ender');
    expect(printer('ender').readiness).toBe('ready');
    fleet.resume('x1c');
    expect(printer('x1c').readiness).toBe('printing');
  });
});
