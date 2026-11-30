import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';

import { FLEET } from '../../core/fleet/fleet';
import { duration, greeting, printingHeadline } from '../../core/format';
import { Icon } from '../../design-system/icon';
import { Thumbnail } from '../../design-system/thumbnail';
import { PrinterCard } from './printer-card';

/** UC-06: the home screen — every printer at a glance, and what needs a human. */
@Component({
  selector: 'l3-workshop',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [PrinterCard, Icon, Thumbnail],
  templateUrl: './workshop.html',
  styleUrl: './workshop.css',
})
export class WorkshopPage {
  protected readonly fleet = inject(FLEET);
  /** Wall clock for "done at" and "ago", refreshed with the fleet. */
  protected readonly now = computed(() => {
    this.fleet.printers();
    return Date.now();
  });
  protected readonly date = signal(new Date());

  protected readonly counts = computed(() => {
    const ps = this.fleet.printers();
    return {
      printing: ps.filter((p) => p.readiness === 'printing').length,
      waiting: ps.filter((p) => p.readiness === 'awaiting-bed-clear').length,
      ready: ps.filter((p) => p.readiness === 'ready').length,
    };
  });
  protected readonly hello = computed(() => greeting(this.date()));
  protected readonly headline = computed(() => printingHeadline(this.counts().printing));
  protected readonly dateLine = computed(() =>
    this.date().toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }) +
    ' · ' + this.date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }),
  );
  protected readonly nextFinish = computed(() => {
    const rem = this.fleet.printers().filter((p) => p.job).map((p) => p.job!.remainingSeconds);
    return rem.length ? Math.min(...rem) : undefined;
  });
  protected readonly duration = duration;

  protected nameOf(id: string): string {
    return this.fleet.printers().find((p) => p.id === id)?.name ?? 'Any compatible printer';
  }
}
