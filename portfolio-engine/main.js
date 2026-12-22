import { mount } from '@/main.js';
import { engineReady } from '@/portfolio-engine/engine.js';
import PortfolioEngine from '@/portfolio-engine/PortfolioEngine.vue';

// The engine is loaded before anything draws, because the Plan step's figures are its salary
// curves and its tax slabs. The page used to carry its own copy of both so that it could draw
// without waiting; one implementation is worth the wait, and the wait is a local file.
//
// Everything the module exports is synchronous once this resolves, so nothing downstream has
// to know the loading ever happened.
await engineReady();
mount(PortfolioEngine);
