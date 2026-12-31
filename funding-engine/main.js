import init from 'xfingine/funding';
import wasm from 'xfingine/funding/funding_bg.wasm?url';
import { mount } from '@/main.js';
import FundingEngine from '@/funding-engine/FundingEngine.vue';
import { start } from '@/funding-engine/store.js';

// The engine is loaded, and a shared link read, before anything draws: both are quick, and the page then never
// shows one comparison and swaps it for another.
await init({ module_or_path: wasm });
await start();
mount(FundingEngine);
