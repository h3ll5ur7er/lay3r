import { ChangeDetectionStrategy, Component } from '@angular/core';

/** The lay3r mark: four layers, the newest one hot. */
@Component({
  selector: 'l3-logo',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<svg viewBox="0 0 34 34" fill="none" role="img" aria-label="lay3r">
    <rect x="5" y="24" width="24" height="4.2" rx="2.1" fill="var(--text)" />
    <rect x="8" y="17.6" width="18" height="4.2" rx="2.1" fill="var(--text)" opacity=".72" />
    <rect x="11" y="11.2" width="12" height="4.2" rx="2.1" fill="var(--text)" opacity=".46" />
    <rect x="14" y="4.8" width="6" height="4.2" rx="2.1" fill="var(--hot)" />
  </svg>`,
  styles: `:host { display: grid; place-items: center; } svg { width: 34px; height: 34px; }`,
})
export class Logo {}
