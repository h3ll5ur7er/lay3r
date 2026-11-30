import { ChangeDetectionStrategy, Component, ElementRef, computed, effect, inject, input } from '@angular/core';
import { DomSanitizer } from '@angular/platform-browser';

import { MODEL_ART } from './art/models.generated';

let uid = 0;

/**
 * The signature element (docs/Design/Design-language.md): the job's own model fills up from the
 * bottom. Ghost silhouette for what is still to print, the shaded model for what is done, layer
 * lines as texture and a hot line at the current layer.
 *
 * The heavy static SVG is injected once per model; only the cut height changes with progress.
 */
@Component({
  selector: 'l3-layer-progress',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { role: 'img', '[attr.aria-label]': 'label()', '[innerHTML]': 'svg()' },
  template: '',
  styles: `
    :host { display: block; }
    :host ::ng-deep svg { display: block; width: 100%; height: 100%; }
    :host ::ng-deep .ghost [data-f] { fill: var(--surface-3); stroke: var(--surface-3); stroke-width: 0.4; }
    :host ::ng-deep .hot { fill: var(--hot); filter: drop-shadow(0 0 2.5px var(--hot)); transition: y 300ms ease; }
    :host ::ng-deep .cut { transition: y 300ms ease, height 300ms ease; }
  `,
})
export class LayerProgress {
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly sanitizer = inject(DomSanitizer);
  private readonly id = `lp${++uid}`;

  /** Key into MODEL_ART. */
  readonly model = input.required<string>();
  /** 0 … 1 */
  readonly progress = input.required<number>();

  protected readonly label = computed(() => `${Math.round(this.progress() * 100)} % printed`);

  protected readonly svg = computed(() => {
    const art = MODEL_ART[this.model()];
    if (!art) return '';
    const id = this.id;
    const [, , , h] = art.viewBox.split(' ').map(Number);
    // trusted: generated at build time from procedural meshes (models.generated.ts)
    return this.sanitizer.bypassSecurityTrustHtml(`
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="${art.viewBox}" preserveAspectRatio="xMidYMax meet">
        <defs>
          <clipPath id="${id}-done"><rect class="cut" x="${art.x0}" y="${art.yBottom}" width="${art.width}" height="${h}"/></clipPath>
          <clipPath id="${id}-sil">${art.silhouette}</clipPath>
          <pattern id="${id}-lines" width="4" height="1.6" patternUnits="userSpaceOnUse"><rect width="4" height="0.55" fill="rgba(0,0,0,0.22)"/></pattern>
        </defs>
        <g class="ghost">${art.ghost}</g>
        <g clip-path="url(#${id}-done)">${art.solid}
          <rect x="${art.x0}" y="${art.yTop - 2}" width="${art.width}" height="${art.yBottom - art.yTop + 4}" fill="url(#${id}-lines)" clip-path="url(#${id}-sil)"/>
        </g>
        <g clip-path="url(#${id}-sil)"><rect class="hot" x="${art.x0}" y="${art.yBottom}" width="${art.width}" height="1.8"/></g>
      </svg>`);
  });

  constructor() {
    // move only the cut and the hot line when progress changes
    effect(() => {
      const art = MODEL_ART[this.model()];
      const p = Math.min(1, Math.max(0, this.progress()));
      this.svg(); // re-run after the SVG was (re)created
      if (!art) return;
      queueMicrotask(() => {
        const root = this.host.nativeElement;
        const yCut = art.yBottom - (art.yBottom - art.yTop) * p;
        const cut = root.querySelector<SVGRectElement>('.cut');
        const hot = root.querySelector<SVGRectElement>('.hot');
        cut?.setAttribute('y', String(yCut));
        cut?.setAttribute('height', String(art.yBottom - yCut + 4));
        hot?.setAttribute('y', String(yCut - 0.9));
        hot?.setAttribute('opacity', p > 0 && p < 1 ? '1' : '0');
      });
    });
  }
}
