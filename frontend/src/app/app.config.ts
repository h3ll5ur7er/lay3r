import { ApplicationConfig, inject, provideAppInitializer, provideBrowserGlobalErrorListeners } from '@angular/core';
import { provideRouter, withComponentInputBinding } from '@angular/router';

import { routes } from './app.routes';
import { FLEET } from './core/fleet/fleet';
import { SimulatedFleet } from './core/fleet/simulated-fleet';

export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    provideRouter(routes, withComponentInputBinding()),
    // M1: the simulated workshop. M2 swaps in the live fleet client — nothing else changes.
    SimulatedFleet,
    { provide: FLEET, useExisting: SimulatedFleet },
    provideAppInitializer(() => {
      if (!new URLSearchParams(location.search).has('frozen')) inject(SimulatedFleet).run();
    }),
  ],
};
