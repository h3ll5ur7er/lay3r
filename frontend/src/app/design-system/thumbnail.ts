import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { DomSanitizer } from '@angular/platform-browser';

import { THUMBNAILS } from './art/models.generated';

/** A model thumbnail (generated art until real thumbnails come from MeshEngine). */
@Component({
  selector: 'l3-thumbnail',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[innerHTML]': 'svg()' },
  template: '',
  styles: `:host { display: grid; place-items: center; } :host ::ng-deep svg { width: 100%; height: 100%; }`,
})
export class Thumbnail {
  private readonly sanitizer = inject(DomSanitizer);
  readonly model = input.required<string>();
  protected readonly svg = computed(() => this.sanitizer.bypassSecurityTrustHtml(THUMBNAILS[this.model()] ?? ''));
}
