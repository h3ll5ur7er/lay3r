import { Routes } from '@angular/router';

export const routes: Routes = [
  { path: '', pathMatch: 'full', redirectTo: 'workshop' },
  { path: 'workshop', title: 'Workshop · lay3r', loadComponent: () => import('./features/workshop/workshop').then((m) => m.WorkshopPage) },
  { path: '**', title: 'Coming in M1 · lay3r', loadComponent: () => import('./features/coming-soon').then((m) => m.ComingSoonPage) },
];
