<script setup>
import { computed, ref } from 'vue';

// Lines over a shared, evenly spaced scale. The lines stretch with the page, while all text is laid over them at its own
// size, so it reads the same on a phone. Pointing at the chart, or the arrow keys, shows every line's figure there.
const props = defineProps({
  points: { type: Array, required: true }, // what each step along the scale is called, such as '8%'
  lines: { type: Array, required: true }, // [{ name, values, color: 1 to 9 of the theme's chart colours, dash, faint }]
  format: { type: Function, required: true }, // short money, for the scale
  exact: { type: Function, required: true }, // money in full
  label: { type: String, required: true }, // what a screen reader says
  gap: Boolean, // shades between the first two lines
});
const H = 100;
const stroke = (line) => `hsl(var(--chart-${line.color}))`;
const last = computed(() => props.points.length - 1);
// Round steps of 1, 2 or 5 that always take in zero.
const scale = computed(() => {
  const all = props.lines.flatMap((l) => l.values);
  const low = Math.min(0, ...all), high = Math.max(0, ...all), rough = (high - low || 1) / 4, ten = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 5, 10].map((n) => n * ten).find((n) => n >= rough);
  const from = Math.floor(low / step), to = Math.max(Math.ceil(high / step), from + 1);
  return { low: from * step, high: to * step, ticks: Array.from({ length: to - from + 1 }, (_, i) => (from + i) * step) };
});
const x = (i) => (i / Math.max(last.value, 1)) * 100;
const y = (v) => ((scale.value.high - v) / (scale.value.high - scale.value.low)) * H;
const path = (values) => values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(2)} ${y(v).toFixed(2)}`).join('');
const between = computed(() => { const [a, b] = props.lines, back = b.values.map((v, i) => `L${x(i).toFixed(2)} ${y(v).toFixed(2)}`).toReversed(); return `${path(a.values)}${back.join('')}Z`; });
const named = computed(() => { const n = Math.min(4, last.value); return [...new Set(Array.from({ length: n + 1 }, (_, i) => Math.round((i / Math.max(n, 1)) * last.value)))]; });
const crowded = computed(() => named.value.length > 3 && props.points[0].length > 4); // on a phone, for months
const shift = (i) => (i === 0 ? '0' : i === last.value ? '-100%' : '-50%');

const at = ref(null), plot = ref(null);
const keep = (i) => Math.max(0, Math.min(last.value, i));
const point = (e) => { const r = plot.value.getBoundingClientRect(); at.value = keep(Math.round(((e.clientX - r.left) / r.width) * last.value)); };
const step = (d) => { at.value = keep((at.value ?? (d > 0 ? -1 : last.value + 1)) + d); };
</script>

<template>
  <div class="space-y-3">
    <ul v-if="lines.length > 1" class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
      <li v-for="l in lines" :key="l.name" class="flex items-center gap-2"><svg width="22" height="4" aria-hidden="true"><line x1="0" x2="22" y1="2" y2="2" stroke-width="2" :style="{ stroke: stroke(l) }" :stroke-dasharray="l.dash" /></svg>{{ l.name }}</li>
    </ul>
    <div class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2 text-xs tabular-nums text-muted-foreground">
      <div class="relative h-52 text-right" aria-hidden="true">
        <!-- Unseen, so the column is as wide as its widest figure -->
        <span v-for="t in scale.ticks" :key="t" class="invisible block h-0 whitespace-nowrap">{{ format(t) }}</span>
        <span v-for="t in scale.ticks" :key="`at-${t}`" class="absolute right-0 -translate-y-1/2 whitespace-nowrap" :style="{ top: `${y(t)}%` }">{{ format(t) }}</span>
      </div>
      <div
        ref="plot" class="relative h-52 cursor-crosshair touch-pan-y outline-none focus-visible:ring-2 focus-visible:ring-ring" role="img" tabindex="0" :aria-label="`${label} Use the arrow keys to read each point.`"
        @pointermove="point" @pointerdown="point" @pointerleave="at = null" @keydown.left.prevent="step(-1)" @keydown.right.prevent="step(1)" @blur="at = null"
      >
        <svg :viewBox="`0 0 100 ${H}`" preserveAspectRatio="none" class="absolute inset-0 h-full w-full overflow-visible" aria-hidden="true">
          <path v-if="gap" :d="between" :style="{ fill: stroke(lines[0]) }" fill-opacity="0.2" />
          <line v-for="t in scale.ticks" :key="t" x1="0" x2="100" :y1="y(t)" :y2="y(t)" :class="t === 0 ? 'stroke-muted-foreground' : 'stroke-border'" vector-effect="non-scaling-stroke" />
          <path v-for="l in lines" :key="l.name" :d="path(l.values)" fill="none" stroke-width="2" stroke-linejoin="round" :style="{ stroke: stroke(l) }" :stroke-opacity="l.faint ? 0.4 : 1" :stroke-dasharray="l.dash" vector-effect="non-scaling-stroke" />
          <line v-if="at !== null" :x1="x(at)" :x2="x(at)" y1="0" :y2="H" class="stroke-foreground" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" />
        </svg>
        <template v-if="at !== null">
          <span v-for="l in lines" :key="l.name" class="absolute h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-card" :style="{ left: `${x(at)}%`, top: `${y(l.values[at])}%`, background: stroke(l) }" />
          <div class="pointer-events-none absolute top-1 z-10 w-56 max-w-full space-y-0.5 rounded-md border bg-card px-2.5 py-1.5 text-foreground shadow-sm" :style="{ [x(at) > 50 ? 'right' : 'left']: `max(0px, min(${x(at) > 50 ? 100 - x(at) : x(at)}% + 10px, 100% - 14rem))` }" aria-live="polite">
            <p class="font-semibold">{{ points[at] }}</p>
            <p v-for="l in lines" :key="l.name" class="flex justify-between gap-4"><span class="text-muted-foreground">{{ l.name }}</span><span>{{ exact(l.values[at]) }}</span></p>
          </div>
        </template>
      </div>
      <span />
      <div class="relative mt-1.5 h-4" aria-hidden="true"><span v-for="(i, k) in named" :key="i" class="absolute whitespace-nowrap" :class="crowded && k % 2 && 'hidden sm:inline'" :style="{ left: `${x(i)}%`, transform: `translateX(${shift(i)})` }">{{ points[i] }}</span></div>
    </div>
  </div>
</template>
