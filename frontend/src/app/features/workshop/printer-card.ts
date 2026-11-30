import { ChangeDetectionStrategy, Component, computed, input, output } from '@angular/core';

import { PrinterView } from '../../core/fleet/model';
import { ago, clockAfter, duration } from '../../core/format';
import { Icon } from '../../design-system/icon';
import { LayerProgress } from '../../design-system/layer-progress';

/** One printer on the workshop dashboard. Renders from readiness and capabilities only. */
@Component({
  selector: 'l3-printer-card',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [Icon, LayerProgress],
  host: { class: 'card printer', '[class.waiting]': 'p().readiness === "awaiting-bed-clear"', '[attr.data-printer]': 'p().id' },
  template: `
    <header>
      <div class="grow">
        <h2>{{ p().name }}</h2>
        <div class="model"><l3-icon [name]="p().transport === 'lan' ? 'wifi' : 'usb'" size="s" />{{ p().detail }}</div>
      </div>
      @switch (p().readiness) {
        @case ('printing') { <span class="pill live"><span class="dot live"></span>Printing</span> }
        @case ('paused') { <span class="pill wait"><l3-icon name="pause" size="s" />Paused</span> }
        @case ('awaiting-bed-clear') { <span class="pill wait"><l3-icon name="hand" size="s" />Clear the bed</span> }
        @case ('ready') { <span class="pill ok"><span class="dot"></span>Ready</span> }
        @case ('offline') { <span class="pill">Offline</span> }
        @case ('error') { <span class="pill bad">Error</span> }
      }
    </header>

    <div class="body">
      @if (p().job; as job) {
        <l3-layer-progress class="art" [model]="job.art" [progress]="job.progress" />
        <div>
          <div class="job">{{ job.name }}</div>
          <div class="pct tnum">{{ percent() }}<small>%</small></div>
          <div class="eta"><b>{{ remaining() }}</b> left · done <b>{{ doneAt() }}</b></div>
          <div class="layer"><span class="mono">L {{ job.layer }}/{{ job.layers }}</span>
            <div class="bar"><i [style.width.%]="job.progress * 100" [style.background]="p().material.hex"></i></div>
          </div>
          @if (can('pause-stop')) {
            <div class="actions">
              @if (p().readiness === 'paused') {
                <button class="btn sm" (click)="resume.emit()"><l3-icon name="play" size="s" />Resume</button>
              } @else {
                <button class="btn sm ghost" (click)="pause.emit()"><l3-icon name="pause" size="s" />Pause</button>
              }
            </div>
          }
        </div>
      } @else if (p().readiness === 'awaiting-bed-clear') {
        <l3-layer-progress class="art" [model]="p().lastJob?.art ?? 'phone-stand'" [progress]="1" />
        <div>
          <div class="job"><l3-icon name="circle-check" size="s" class="ok" />{{ p().lastJob?.name ?? 'Job' }} finished</div>
          <div class="eta">{{ finishedAgo() }} · {{ lastDuration() }} · {{ p().lastJob?.grams }} g</div>
          <div class="cta">
            <button class="btn primary" (click)="bedClear.emit(true)"><l3-icon name="check" size="s" />Bed is clear — start next</button>
            <button class="btn sm ghost" (click)="bedClear.emit(false)">Bed is clear, nothing next</button>
          </div>
        </div>
      } @else {
        <div class="drop"><l3-icon name="upload" /><b>Drop a model here</b>to prepare it for the {{ p().name }}<br />{{ p().bed_mm[0] }} × {{ p().bed_mm[1] }} · 0.4 mm</div>
        <div>
          <div class="ready-big">Ready</div>
          <div class="eta">Bed clear · {{ p().material.material }} {{ p().material.colourName }} loaded</div>
        </div>
      }
    </div>

    <footer>
      <div class="telemetry" [class.stale]="stale()">
        <div class="tm" [class.heating]="heating(p().nozzle)"><l3-icon name="flame" /><b>{{ round(p().nozzle.current) }}°</b>
          @if (p().nozzle.target > 0) { <span class="of">/{{ p().nozzle.target }}</span> }
        </div>
        <div class="tm" [class.heating]="heating(p().bed)"><l3-icon name="layers-2" /><b>{{ round(p().bed.current) }}°</b>
          @if (p().bed.target > 0) { <span class="of">/{{ p().bed.target }}</span> }
        </div>
      </div>
      <div class="filament"><span class="swatch" [style.background]="p().material.hex"></span>{{ p().material.material }} · {{ p().material.colourName }}
        @if (p().material.slot) { <span class="faint">AMS {{ p().material.slot }}</span> }
      </div>
    </footer>
  `,
  styleUrl: './printer-card.css',
})
export class PrinterCard {
  readonly p = input.required<PrinterView>();
  readonly now = input.required<number>();
  readonly bedClear = output<boolean>();
  readonly pause = output<void>();
  readonly resume = output<void>();

  protected readonly percent = computed(() => Math.floor((this.p().job?.progress ?? 0) * 100));
  protected readonly remaining = computed(() => duration(this.p().job?.remainingSeconds ?? 0));
  protected readonly doneAt = computed(() => clockAfter(new Date(this.now()), this.p().job?.remainingSeconds ?? 0));
  protected readonly finishedAgo = computed(() => ago(this.now(), this.p().lastJob?.finishedAt ?? this.now()));
  protected readonly lastDuration = computed(() => duration(this.p().lastJob?.durationSeconds ?? 0));
  /** Telemetry older than 10 s is shown as stale, never as fine (UC-06). */
  protected readonly stale = computed(() => this.now() - this.p().updatedAt > 10_000);

  protected can(c: Parameters<PrinterView['capabilities']['has']>[0]): boolean {
    return this.p().capabilities.has(c);
  }

  protected heating(t: { current: number; target: number }): boolean {
    return t.target > 0 && Math.abs(t.current - t.target) > 2;
  }

  protected round(x: number): number {
    return Math.round(x);
  }
}
