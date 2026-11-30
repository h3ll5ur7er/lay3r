/**
 * The client's view of the fleet. Mirrors the FleetManager twin (docs/Architecture/Service-architecture.md):
 * readiness, live telemetry with timestamps, loaded material (MB-1) and the capability set (MB-7).
 * The UI renders from capabilities only — never from the printer model.
 */

export type Readiness = 'printing' | 'paused' | 'awaiting-bed-clear' | 'ready' | 'offline' | 'error';

export type Capability = 'status' | 'temperatures' | 'start' | 'pause-stop' | 'tune' | 'upload' | 'reports-position' | 'ams' | 'camera';

export interface Temperature {
  current: number;
  target: number;
}

export interface LoadedMaterial {
  material: string;
  colourName: string;
  hex: string;
  /** AMS slot, when the printer has one. */
  slot?: number;
}

export interface RunningJob {
  id: string;
  name: string;
  /** Key into MODEL_ART for the layer-fill progress. */
  art: string;
  progress: number;
  layer: number;
  layers: number;
  remainingSeconds: number;
  startedBy: string;
}

export interface FinishedJob {
  id: string;
  name: string;
  art: string;
  finishedAt: number;
  durationSeconds: number;
  grams: number;
}

export interface PrinterView {
  id: string;
  name: string;
  vendor: string;
  transport: 'lan' | 'usb';
  detail: string;
  readiness: Readiness;
  capabilities: ReadonlySet<Capability>;
  nozzle: Temperature;
  bed: Temperature;
  material: LoadedMaterial;
  job?: RunningJob;
  lastJob?: FinishedJob;
  bed_mm: [number, number];
  /** When the telemetry was last updated (ms since epoch). Stale data is shown as stale. */
  updatedAt: number;
}

export interface QueuedJob {
  id: string;
  name: string;
  thumbnail: string;
  target: string;
  durationSeconds: number;
  needsApproval?: boolean;
}

export interface Attention {
  id: string;
  kind: 'bed-clear' | 'filament-low';
  printerId: string;
  title: string;
  detail: string;
  thumbnail?: string;
}
