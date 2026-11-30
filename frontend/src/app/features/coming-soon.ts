import { ChangeDetectionStrategy, Component } from '@angular/core';
import { RouterLink } from '@angular/router';

@Component({
  selector: 'l3-coming-soon',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink],
  template: `<section>
    <div class="eyebrow">M1 · clickable mock</div>
    <h1 class="display">Not built yet.</h1>
    <p class="muted">This part of lay3r is designed (see the mockups) and comes next. <a routerLink="/workshop">Back to the workshop</a>.</p>
  </section>`,
  styles: `section { padding: 64px 32px; } h1 { font-size: 46px; margin: 8px 0; } a { color: var(--hot-2); }`,
})
export class ComingSoonPage {}
