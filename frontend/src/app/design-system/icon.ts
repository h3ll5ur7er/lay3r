import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer } from '@angular/platform-browser';

import { ICONS } from './icons/icons.generated';

/** A Lucide icon by name, inheriting colour and size from the context. */
@Component({
  selector: 'l3-icon',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: 'icon', '[class.s]': 'size() === "s"', '[class.l]': 'size() === "l"', 'aria-hidden': 'true', '[innerHTML]': 'svg()' },
  template: '',
})
export class Icon {
  private readonly sanitizer = inject(DomSanitizer);
  readonly name = input.required<string>();
  readonly size = input<'s' | 'm' | 'l'>('m');
  protected readonly svg = computed(() =>
    this.sanitizer.bypassSecurityTrustHtml(
      // trusted: generated at build time from the Lucide set, never user input
      `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">${ICONS[this.name()] ?? ''}</svg>`,
    ),
  );
}
