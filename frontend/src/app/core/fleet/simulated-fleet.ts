import { Injectable, OnDestroy, computed, signal } from '@angular/core';

import { Fleet } from './fleet';
import { Attention, Capability, PrinterView, QueuedJob } from './model';

const BAMBU: ReadonlySet<Capability> = new Set(['status', 'temperatures', 'start', 'pause-stop', 'tune', 'upload', 'ams']);
const MARLIN: ReadonlySet<Capability> = new Set(['status', 'temperatures', 'start', 'pause-stop', 'tune', 'reports-position']);

/** Simulated seconds per real second: a print visibly moves while you watch the mock. */
const SPEED = 30;

/**
 * The simulated workshop of the M1 clickable mock: the owner's four printers in four states.
 * Deterministic given the same `tick` calls, so it is unit-testable.
 */
@Injectable()
export class SimulatedFleet implements Fleet, OnDestroy {
  private readonly state = signal<PrinterView[]>(initialPrinters(Date.now()));
  private readonly queued = signal<QueuedJob[]>(initialQueue());
  private timer?: ReturnType<typeof setInterval>;

  readonly printers = this.state.asReadonly();
  readonly queue = this.queued.asReadonly();
  readonly attention = computed<Attention[]>(() => deriveAttention(this.state()));

  /** Start the real-time simulation (not used in unit tests). */
  run(): void {
    this.timer ??= setInterval(() => this.tick(1, Date.now()), 1000);
  }

  ngOnDestroy(): void {
    clearInterval(this.timer);
  }

  /** Advance the simulation by `realSeconds`. */
  tick(realSeconds: number, now: number): void {
    const dt = realSeconds * SPEED;
    this.state.update((ps) => ps.map((p) => advance(p, dt, now)));
  }

  confirmBedClear(printerId: string, startNext: boolean): void {
    const next = startNext ? this.queued().find((q) => q.target === printerId) : undefined;
    this.state.update((ps) =>
      ps.map((p) => {
        if (p.id !== printerId || p.readiness !== 'awaiting-bed-clear') return p;
        if (!next) return { ...p, readiness: 'ready', lastJob: undefined };
        return {
          ...p,
          readiness: 'printing',
          lastJob: undefined,
          nozzle: { current: p.nozzle.current, target: 220 },
          bed: { current: p.bed.current, target: 60 },
          job: { id: next.id, name: next.name, art: 'phone-stand', progress: 0, layer: 1, layers: 96, remainingSeconds: next.durationSeconds, startedBy: 'Sam' },
        };
      }),
    );
    if (next) this.queued.update((q) => q.filter((j) => j.id !== next.id));
  }

  pause(printerId: string): void {
    this.setReadiness(printerId, 'printing', 'paused');
  }

  resume(printerId: string): void {
    this.setReadiness(printerId, 'paused', 'printing');
  }

  stop(printerId: string): void {
    this.state.update((ps) =>
      ps.map((p) =>
        p.id === printerId && p.job
          ? { ...p, readiness: 'awaiting-bed-clear', job: undefined, nozzle: { ...p.nozzle, target: 0 }, bed: { ...p.bed, target: 0 } }
          : p,
      ),
    );
  }

  private setReadiness(id: string, from: PrinterView['readiness'], to: PrinterView['readiness']): void {
    this.state.update((ps) => ps.map((p) => (p.id === id && p.readiness === from ? { ...p, readiness: to } : p)));
  }
}

function advance(p: PrinterView, dt: number, now: number): PrinterView {
  const towards = (t: { current: number; target: number }) => {
    const goal = Math.max(t.target, 22);
    const step = Math.sign(goal - t.current) * Math.min(Math.abs(goal - t.current), dt * 0.4);
    return { current: Math.round((t.current + step) * 10) / 10, target: t.target };
  };
  let next: PrinterView = { ...p, nozzle: towards(p.nozzle), bed: towards(p.bed), updatedAt: now };
  if (p.readiness === 'printing' && p.job) {
    const total = p.job.remainingSeconds / Math.max(1e-6, 1 - p.job.progress);
    const remaining = Math.max(0, p.job.remainingSeconds - dt);
    const progress = Math.min(1, 1 - remaining / total);
    if (remaining <= 0) {
      next = {
        ...next,
        readiness: 'awaiting-bed-clear',
        job: undefined,
        nozzle: { ...next.nozzle, target: 0 },
        bed: { ...next.bed, target: 0 },
        lastJob: { id: p.job.id, name: p.job.name, art: p.job.art, finishedAt: now, durationSeconds: total, grams: 41 },
      };
    } else {
      next = { ...next, job: { ...p.job, progress, remainingSeconds: remaining, layer: Math.max(1, Math.round(progress * p.job.layers)) } };
    }
  }
  return next;
}

function deriveAttention(ps: readonly PrinterView[]): Attention[] {
  const items: Attention[] = [];
  for (const p of ps) {
    if (p.readiness === 'awaiting-bed-clear') {
      items.push({
        id: `bed-${p.id}`,
        kind: 'bed-clear',
        printerId: p.id,
        title: `${p.name} is done`,
        detail: p.lastJob ? `Take the ${p.lastJob.name.toLowerCase()} off the plate, then start the next job.` : 'Clear the plate.',
        thumbnail: p.lastJob?.art,
      });
    }
  }
  items.push({ id: 'ams-3', kind: 'filament-low', printerId: 'x1c', title: 'AMS slot 3 is low', detail: 'PLA Basic White ≈ 40 g left. The cable clips need 52 g.' });
  return items;
}

function initialPrinters(now: number): PrinterView[] {
  return [
    {
      id: 'x1c', name: 'X1 Carbon', vendor: 'Bambu Lab', transport: 'lan', detail: 'Bambu Lab · LAN · AMS', readiness: 'printing', capabilities: BAMBU,
      nozzle: { current: 250, target: 250 }, bed: { current: 70, target: 70 }, material: { material: 'PETG', colourName: 'Jade', hex: '#2DB59B', slot: 2 },
      job: { id: 'j-cup', name: 'Gear pen cup', art: 'gear-cup', progress: 0.46, layer: 32, layers: 70, remainingSeconds: 5160, startedBy: 'Sam' },
      bed_mm: [256, 256], updatedAt: now,
    },
    {
      id: 'mk3s', name: 'MK3S+', vendor: 'Prusa', transport: 'usb', detail: 'Prusa · USB · streamed by lay3r', readiness: 'printing', capabilities: MARLIN,
      nozzle: { current: 215, target: 215 }, bed: { current: 60, target: 60 }, material: { material: 'PLA', colourName: 'Cobalt', hex: '#5B7CFA' },
      job: { id: 'j-planter', name: 'Twisted planter', art: 'planter', progress: 0.71, layer: 398, layers: 560, remainingSeconds: 7500, startedBy: 'Sam' },
      bed_mm: [250, 210], updatedAt: now,
    },
    {
      id: 'a1', name: 'A1 mini', vendor: 'Bambu Lab', transport: 'lan', detail: 'Bambu Lab · LAN', readiness: 'awaiting-bed-clear', capabilities: BAMBU,
      nozzle: { current: 41, target: 0 }, bed: { current: 36, target: 0 }, material: { material: 'PLA', colourName: 'Sakura', hex: '#F09AB8' },
      lastJob: { id: 'j-stand', name: 'Phone stand', art: 'phone-stand', finishedAt: now - 12 * 60_000, durationSeconds: 4080, grams: 41 },
      bed_mm: [180, 180], updatedAt: now,
    },
    {
      id: 'ender', name: 'Ender 5 Pro', vendor: 'Creality', transport: 'usb', detail: 'Creality · USB · Marlin', readiness: 'ready', capabilities: MARLIN,
      nozzle: { current: 24, target: 0 }, bed: { current: 23, target: 0 }, material: { material: 'PLA', colourName: 'Bone', hex: '#E6DFD0' },
      bed_mm: [220, 220], updatedAt: now,
    },
  ];
}

function initialQueue(): QueuedJob[] {
  return [
    { id: 'q-clip', name: 'Cable clip ×6', thumbnail: 'clip', target: 'a1', durationSeconds: 2280 },
    { id: 'q-gears', name: 'Planetary gear set', thumbnail: 'gear', target: 'x1c', durationSeconds: 8100 },
    { id: 'q-bin', name: 'Gridfinity bin 2×3', thumbnail: 'box', target: 'any', durationSeconds: 10920 },
    { id: 'q-divider', name: 'Drawer divider', thumbnail: 'box-jade', target: 'ender', durationSeconds: 4200, needsApproval: true },
  ];
}
