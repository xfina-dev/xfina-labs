<script setup>
import { computed, ref } from 'vue';
import { monthOf } from './comparison.js';
import { monthsOf, startsIn } from './pastRates.js';

// The repo rate since 2001, and the month of it to start from: by the slider, or by pointing at the chart.
const props = defineProps({ history: { type: Array, required: true } });
const month = defineModel({ type: String, required: true });
const rows = computed(() => monthsOf(props.history)), last = computed(() => rows.value.length - 1);
const furthest = computed(() => startsIn(rows.value).length - 1);
const at = computed(() => Math.max(0, rows.value.findIndex((r) => r.month === month.value)));
const pick = (i) => { month.value = rows.value[Math.max(0, Math.min(furthest.value, i))].month; };
const name = (row) => monthOf(`${row.month}-01`, 0);
const said = computed(() => `${name(rows.value[at.value])}, at ${rows.value[at.value].rate}%`);

const H = 100;
const x = (i) => (i / last.value) * 100;
const top = computed(() => Math.max(...rows.value.map((r) => r.rate))), low = computed(() => Math.min(...rows.value.map((r) => r.rate)));
const y = (rate) => 4 + ((top.value - rate) / (top.value - low.value || 1)) * (H - 8);
const line = (from, to) => rows.value.slice(from, to + 1).map((r, k) => (k ? `H${x(from + k).toFixed(2)}V${y(r.rate).toFixed(2)}` : `M${x(from).toFixed(2)} ${y(r.rate).toFixed(2)}`)).join('');
const plot = ref(null);
const point = (e) => { const r = plot.value.getBoundingClientRect(); pick(Math.round(((e.clientX - r.left) / r.width) * last.value)); };
const drag = (e) => { if (e.buttons) point(e); };
</script>

<template>
  <div class="space-y-1">
    <div class="flex justify-between gap-3 text-sm"><span>Start from</span><span class="font-semibold tabular-nums">{{ said }}</span></div>
    <!-- Inset by half the slider's thumb, so the thumb sits under the month it is on -->
    <div class="px-2">
      <div ref="plot" class="relative h-28 cursor-pointer touch-pan-y" aria-hidden="true" @pointerdown="point" @pointermove="drag">
        <svg :viewBox="`0 0 100 ${H}`" preserveAspectRatio="none" class="absolute inset-0 h-full w-full overflow-visible">
          <path :d="line(0, at)" class="fill-none stroke-muted-foreground/50" stroke-width="2" vector-effect="non-scaling-stroke" />
          <path :d="line(at, last)" class="fill-none stroke-primary" stroke-width="2" vector-effect="non-scaling-stroke" />
          <line :x1="x(at)" :x2="x(at)" y1="0" :y2="H" class="stroke-foreground" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" />
        </svg>
        <span class="absolute h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-primary ring-2 ring-card" :style="{ left: `${x(at)}%`, top: `${y(rows[at].rate)}%` }" />
      </div>
      <input
        type="range" min="0" :max="furthest" :value="at" class="-ml-2 block h-6 cursor-pointer accent-primary" :style="{ width: `calc(${x(furthest)}% + 1rem)` }"
        aria-label="Month to start from" :aria-valuetext="said" @input="pick(Number($event.target.value))"
      />
      <div class="flex justify-between text-xs text-muted-foreground"><span>{{ name(rows[0]) }}</span><span>{{ name(rows[last]) }}</span></div>
    </div>
  </div>
</template>
