<script setup>
import { computed } from 'vue';
import { Plus, X } from 'lucide-vue-next';
import { Button, Field } from 'xfina-ui';
import { dayAfter, rupees, totalShare } from './comparison.js';

// When each part of the price falls due, and how much of it. Custom stages can be edited; equal ones (`fixed`) are only shown.
const props = defineProps({ stages: { type: Array, required: true }, price: { type: [Number, String], required: true }, date: { type: String, required: true }, fixed: Boolean });
const total = computed(() => totalShare(props.stages));
const add = () => props.stages.push({ after: (Number(props.stages.at(-1).after) || 0) + 6, share: Math.max(0, Math.round((100 - total.value) * 100) / 100) || '' });
const amount = (s) => rupees((Number(props.price) || 0) * (Number(s.share) || 0) / 100);
const day = (s) => (s.after === '' ? '' : dayAfter(props.date, Number(s.after))) || '–';
// On a phone the amount goes under the date. Equal and custom stages share their columns, so switching moves none.
const ROW = 'grid grid-cols-[1fr_4rem_5rem_2rem] items-center gap-x-2 sm:grid-cols-[7rem_5.5rem_5.5rem_1fr_2rem] sm:gap-x-3';
</script>

<template>
  <!-- Up to 100 rows, so it scrolls. -->
  <div v-if="fixed" class="max-h-72 overflow-y-auto sm:max-w-lg" role="region" aria-label="Each payment" tabindex="0">
    <table class="block text-sm [&_td]:p-0 [&_th]:p-0">
      <thead class="sticky top-0 block bg-card pb-1 text-muted-foreground">
        <tr :class="ROW" class="text-left"><th class="font-normal">Date</th><th class="font-normal">Month</th><th class="font-normal">Share</th><th class="hidden text-right font-normal sm:block">Amount</th></tr>
      </thead>
      <tbody class="block tabular-nums">
        <tr v-for="s in stages" :key="s.after" :class="ROW" class="border-t border-border py-1.5">
          <td>{{ day(s) }}<span class="block text-xs text-muted-foreground sm:hidden">{{ amount(s) }}</span></td>
          <td>{{ s.after }}</td><td>{{ Math.round(s.share * 100) / 100 }}%</td>
          <td class="hidden text-right text-muted-foreground sm:block">{{ amount(s) }}</td>
        </tr>
      </tbody>
    </table>
  </div>
  <div v-else class="space-y-2 sm:max-w-lg">
    <div :class="ROW" class="text-sm text-muted-foreground" aria-hidden="true"><span>Date</span><span>Month</span><span>Share</span><span class="hidden text-right sm:block">Amount</span></div>
    <div v-for="(s, i) in stages" :key="i" :class="ROW">
      <span class="text-sm tabular-nums">{{ day(s) }}<span class="block text-xs text-muted-foreground sm:hidden">{{ amount(s) }}</span></span>
      <Field v-model="s.after" class="space-y-0" type="number" min="0" :disabled="!i"><template #label><span class="sr-only">Stage {{ i + 1 }}: months after the first payment</span></template></Field>
      <Field v-model="s.share" class="space-y-0" type="number" min="0" max="100" unit="%"><template #label><span class="sr-only">Stage {{ i + 1 }}: share of the price</span></template></Field>
      <span class="hidden text-right text-sm tabular-nums text-muted-foreground sm:block">{{ amount(s) }}</span>
      <Button v-if="i" variant="ghost" size="icon" class="h-9 w-8 text-muted-foreground" :aria-label="`Remove stage ${i + 1}`" title="Remove this stage" @click="stages.splice(i, 1)"><X class="h-4 w-4" /></Button>
    </div>
    <div class="flex items-center justify-between gap-3">
      <Button variant="ghost" size="sm" @click="add"><Plus class="mr-2 h-4 w-4" />Add a stage</Button>
      <span class="text-sm tabular-nums text-muted-foreground">Total {{ total }}%</span>
    </div>
    <p class="text-xs text-muted-foreground">Months are counted from the first payment date.</p>
  </div>
</template>
