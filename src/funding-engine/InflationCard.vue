<script setup>
import { computed } from 'vue';
import { Button, Card, CardContent, CardDescription, CardHeader, CardTitle, Field } from 'xfina-ui';
import { INFLATION_FROM, inflationCases, pastYears } from './comparison.js';
import { inflationState } from './pastRates.js';
import { fillInflation } from './store.js';

// Which inflation is taken out of future amounts: what India has had before, or the visitor's own range.
const props = defineProps({ inflation: { type: Object, required: true }, months: { type: Number, default: null }, problem: { type: String, default: undefined } });
const past = computed(() => {
  const { inflation: i, months } = props;
  if (i.from !== 'past' || !i.past) return null;
  const years = pastYears(i.past, months ?? 12);
  return { cases: inflationCases(i, months ?? 12), over: years === 1 ? 'Any one year' : `Any ${years} years` };
});
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">How fast could prices rise?</CardTitle>
      <CardDescription>Turns future amounts into the rupees of the payment date. It never changes which way wins.</CardDescription>
    </CardHeader>
    <CardContent class="space-y-4">
      <div class="grid grid-cols-2 items-start gap-4 sm:grid-cols-4">
        <Field v-model="inflation.from" class="col-span-2" label="Inflation" buttons :options="INFLATION_FROM" />
        <template v-if="inflation.from === 'own'">
          <Field v-model="inflation.min" label="Lowest" type="number" min="0" max="50" unit="%" />
          <Field v-model="inflation.max" label="Highest" type="number" min="0" max="50" unit="%" />
        </template>
        <p v-else-if="past" class="col-span-2 text-xs text-muted-foreground sm:flex sm:h-9 sm:items-center sm:self-end"><span>{{ past.over }} since 2001. Source: IMF via <a href="https://data.xfina.dev/datasets/in-cpi-imf/" class="underline">Xfina Data</a></span></p>
      </div>
      <p v-if="problem" class="text-sm text-status-critical-text">{{ problem }}.</p>
      <dl v-if="past" class="grid grid-cols-3 gap-4 sm:max-w-md">
        <div v-for="c in past.cases" :key="c.label"><dt class="text-xs text-muted-foreground">{{ c.label }}</dt><dd class="font-semibold tabular-nums">{{ c.rate }}% <span class="inline-block text-xs font-normal text-muted-foreground">on average</span></dd></div>
      </dl>
      <p v-else-if="inflation.from === 'past'" class="flex flex-wrap items-center gap-2 text-sm" :class="inflationState === 'failed' ? 'text-status-critical-text' : 'text-muted-foreground'">
        <template v-if="inflationState === 'failed'">Past inflation could not be loaded, so results leave it out. <Button variant="outline" size="sm" @click="fillInflation">Try again</Button></template>
        <template v-else>Loading past inflation…</template>
      </p>
    </CardContent>
  </Card>
</template>
