import { InjectionToken, Signal } from '@angular/core';

import { Attention, PrinterView, QueuedJob } from './model';

/**
 * What the UI may ask of the fleet. Implemented by a simulated fleet in M1 and by the live
 * (WebSocket-backed) client against the app's Edge in M2 — the components do not change (DIP).
 */
export interface Fleet {
  readonly printers: Signal<readonly PrinterView[]>;
  readonly queue: Signal<readonly QueuedJob[]>;
  readonly attention: Signal<readonly Attention[]>;
  /** Readiness AwaitingBedClear → Ready, optionally starting the next queued job (CC-11, ADR-007). */
  confirmBedClear(printerId: string, startNext: boolean): void;
  pause(printerId: string): void;
  resume(printerId: string): void;
  stop(printerId: string): void;
}

export const FLEET = new InjectionToken<Fleet>('Fleet');
