<script setup>
import { computed } from 'vue';
import { Plus, X } from 'lucide-vue-next';
import { Button, Card, CardContent, CardDescription, CardHeader, CardTitle, Field } from 'xfina-ui';
import LineChart from './LineChart.vue';
import StartPicker from './StartPicker.vue';
import { RATE_PATHS, dayAfter, monthOf, ratePath, usesPast } from './comparison.js';
import { monthsOf, ratesState, startsIn } from './pastRates.js';
import { fillRates } from './store.js';

// How interest rates could move, once for every floating loan: as low, average and high as they have before, as they did
// from one month of the past, or by the visitor's own changes. Every one starts at the latest repo rate.
const props = defineProps({
  rates: { type: Object, required: true }, cases: { type: Array, required: true },
  date: { type: String, required: true }, months: { type: Number, required: true }, problem: { type: String, default: undefined },
});
const past = computed(() => usesPast(props.rates));
const now = computed(() => props.rates.past?.now);
const latest = computed(() => props.rates.past?.history?.at(-1)[0]);
const nameOfMonth = (month) => monthOf(`${month}-01`, 0);
// The month the start is on until another is picked: the first time the rate was closest to the latest.
const nearest = () => {
  const starts = startsIn(monthsOf(props.rates.past.history)), away = (r) => Math.abs(r.rate - now.value);
  return starts.reduce((best, r) => (away(r) < away(best) ? r : best)).month;
};
const path = computed({
  get: () => ratePath(props.rates),
  async set(to) {
    const { rates } = props;
    if (to === 'own') { rates.curve = 'own'; if (!rates.own.length) add(); return; }
    rates.curve = 'past';
    if (to === 'all') { rates.follow = 'all'; return; }
    if (!rates.past?.history) await fillRates(); // saved before any month could be picked
    if (rates.past?.history) rates.follow = nearest();
  },
});
// The repo rate in each month of each case.
const COLORS = { low: 2, middle: 1, high: 3 }, DASHES = { low: '4 3', high: '4 3' };
const chart = computed(() => ({
  points: Array.from({ length: props.months + 1 }, (_, m) => monthOf(props.date, m)),
  lines: props.cases.map(({ id, label, changes }) => {
    let at = now.value, next = 0;
    const values = Array.from({ length: props.months + 1 }, (_, m) => {
      while (next < changes.length && changes[next].afterMonths <= m) { at += changes[next].change; next += 1; }
      return Math.max(0, at);
    });
    return { name: props.cases.length > 1 ? `${label}, ${props.cases.find((c) => c.id === id).rate}% on average` : 'Repo rate', values, color: COLORS[id], dash: DASHES[id] };
  }),
}));
const percent = (x) => `${Math.round(x * 100) / 100}%`;
const add = () => {
  const { own } = props.rates;
  own.push({ after: own.length ? (Number(own.at(-1).after) || 0) + 12 : 12, change: own.at(-1)?.change ?? 0.5 });
};
const day = (row) => (row.after === '' ? '' : dayAfter(props.date, Number(row.after))) || '–';
// The repo rate once each change is made.
const levels = computed(() => {
  let at = now.value;
  return props.rates.own.map((row) => { at += Number(row.change) || 0; return now.value == null ? '' : `${Math.round(at * 100) / 100}%`; });
});
// As for custom stages: on a phone the last column goes under the date.
const ROW = 'grid grid-cols-[1fr_4rem_5rem_2rem] items-center gap-x-2 sm:grid-cols-[7rem_5.5rem_5.5rem_1fr_2rem] sm:gap-x-3';
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">How could interest rates move?</CardTitle>
      <CardDescription>Floating loans move as much as the RBI's repo rate{{ now == null ? '' : `, now ${now}%${latest ? ` (${nameOfMonth(latest)})` : ''}` }}. Fixed loans and card EMIs do not.</CardDescription>
    </CardHeader>
    <CardContent class="space-y-4">
      <Field v-model="path" class="sm:max-w-md" label="Repo rate" buttons :options="RATE_PATHS" />
      <StartPicker v-if="path === 'from' && rates.past?.history" v-model="rates.follow" :history="rates.past.history" />
      <div v-if="!past" class="space-y-2 sm:max-w-lg">
        <div v-if="rates.own.length" :class="ROW" class="text-sm text-muted-foreground" aria-hidden="true"><span>Date</span><span>Month</span><span>Change</span><span class="hidden text-right sm:block">Repo rate</span></div>
        <div v-for="(row, i) in rates.own" :key="i" :class="ROW">
          <span class="text-sm tabular-nums">{{ day(row) }}<span class="block text-xs text-muted-foreground sm:hidden">{{ levels[i] }}</span></span>
          <Field v-model="row.after" class="space-y-0" type="number" min="0"><template #label><span class="sr-only">Change {{ i + 1 }}: months after the payment date</span></template></Field>
          <Field v-model="row.change" class="space-y-0" type="number" unit="%"><template #label><span class="sr-only">Change {{ i + 1 }}: rate moves by</span></template></Field>
          <span class="hidden text-right text-sm tabular-nums text-muted-foreground sm:block">{{ levels[i] }}</span>
          <Button variant="ghost" size="icon" class="h-9 w-8 text-muted-foreground" :aria-label="`Remove change ${i + 1}`" title="Remove this change" @click="rates.own.splice(i, 1)"><X class="h-4 w-4" /></Button>
        </div>
        <Button variant="ghost" size="sm" @click="add"><Plus class="mr-2 h-4 w-4" />Add a change</Button>
        <p class="text-xs text-muted-foreground">{{ rates.own.length ? 'Use a minus for a fall, such as -0.5. Remove them all for no change.' : 'No changes: the rate stays as it is today.' }}</p>
      </div>
      <p v-if="problem" class="text-sm text-status-critical-text">{{ problem }}.</p>
      <div v-if="cases.length && now != null" class="space-y-2">
        <p class="text-sm">From today's {{ now }}%<template v-if="path === 'from'">, moving as it did from {{ nameOfMonth(rates.follow) }}</template></p>
        <LineChart v-bind="chart" :format="percent" :exact="percent" label="How the repo rate could move." />
      </div>
      <p v-if="past && rates.past" class="text-xs text-muted-foreground"><template v-if="rates.past.history">Where the past runs out, it is replayed backwards. </template>Source: BIS via <a href="https://data.xfina.dev/datasets/bis-policy-rate-in/" class="underline">Xfina Data</a>, and the RBI</p>
      <p v-if="past && !rates.past" class="flex flex-wrap items-center gap-2 text-sm" :class="ratesState === 'failed' ? 'text-status-critical-text' : 'text-muted-foreground'">
        <template v-if="ratesState === 'failed'">Past interest rates could not be loaded, so floating loans are left out. <Button variant="outline" size="sm" @click="fillRates">Try again</Button></template>
        <template v-else>Loading past interest rates…</template>
      </p>
    </CardContent>
  </Card>
</template>
