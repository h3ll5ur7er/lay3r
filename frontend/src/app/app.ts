import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';

import { FLEET } from './core/fleet/fleet';
import { Icon } from './design-system/icon';
import { Logo } from './design-system/logo';

interface NavItem {
  path: string;
  label: string;
  icon: string;
}

@Component({
  selector: 'app-root',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet, RouterLink, RouterLinkActive, Icon, Logo],
  template: `
    <div class="app">
      <nav class="rail" aria-label="Main">
        <l3-logo class="logo" />
        @for (item of nav; track item.path) {
          <a [routerLink]="item.path" routerLinkActive="on" [attr.aria-label]="item.label">
            <l3-icon [name]="item.icon" />{{ item.label }}
            @if (item.path === 'jobs' && queued() > 0) {
              <span class="badge">{{ queued() }}</span>
            }
          </a>
        }
        <div class="spacer"></div>
        <a routerLink="settings" routerLinkActive="on"><l3-icon name="settings" />Settings</a>
        <div class="health" title="Server health"><span class="dot"></span>Pi 5 · 51°</div>
        <div class="avatar" title="Signed in as Sam">SR</div>
      </nav>
      <main class="main"><router-outlet /></main>
    </div>
  `,
})
export class App {
  private readonly fleet = inject(FLEET);
  protected readonly queued = computed(() => this.fleet.queue().length);
  protected readonly nav: NavItem[] = [
    { path: 'workshop', label: 'Workshop', icon: 'layout-grid' },
    { path: 'prepare', label: 'Prepare', icon: 'cuboid' },
    { path: 'library', label: 'Library', icon: 'library-big' },
    { path: 'jobs', label: 'Jobs', icon: 'list-ordered' },
    { path: 'filament', label: 'Filament', icon: 'disc-3' },
  ];
}
