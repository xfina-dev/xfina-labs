<script setup>
import { computed } from 'vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from 'xfina-ui';

// How far growth, prices and interest rates could each go, on one scale.
const props = defineProps({ growth: { type: Array, required: true }, inflation: { type: Array, required: true }, rates: { type: Array, required: true } }); // [{ rate }], lowest first
const rows = computed(() => [['Your money', props.growth, 'bg-primary'], ['Prices', props.inflation, 'bg-muted-foreground/60'], ['Repo rate', props.rates, 'bg-muted-foreground/60']]
  .filter(([, cases]) => cases.length && cases[0].rate != null)
  .map(([name, cases, fill]) => ({ name, fill, low: cases[0].rate, high: cases.at(-1).rate })));
const top = computed(() => Math.max(1, ...rows.value.map((r) => r.high)));
const range = (r) => (r.low === r.high ? `${r.low}%` : `${r.low}% to ${r.high}%`);
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">Side by side</CardTitle>
      <CardDescription>A year, before tax</CardDescription>
    </CardHeader>
    <CardContent class="space-y-3">
      <div v-for="r in rows" :key="r.name" class="space-y-1.5">
        <div class="flex justify-between gap-3 text-sm"><span>{{ r.name }}</span><span class="tabular-nums text-muted-foreground">{{ range(r) }}</span></div>
        <div class="relative h-2 rounded bg-muted" aria-hidden="true"><span class="absolute h-2 min-w-1 rounded" :class="r.fill" :style="{ left: `${Math.min((r.low / top) * 100, 98)}%`, width: `${((r.high - r.low) / top) * 100}%` }" /></div>
      </div>
      <div v-if="rows.length" class="flex justify-between text-xs text-muted-foreground"><span>0%</span><span>{{ top }}%</span></div>
    </CardContent>
  </Card>
</template>
