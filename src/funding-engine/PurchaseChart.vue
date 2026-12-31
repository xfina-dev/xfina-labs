<script setup>
import { computed } from 'vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from 'xfina-ui';
import PaymentStrip from './PaymentStrip.vue';
import { dayOf, monthOf, rupees } from './comparison.js';

const props = defineProps({ date: { type: String, required: true }, due: { type: Array, default: null } }); // [{ month, paid }], or null while the price is unfinished
const last = computed(() => props.due.at(-1).month);
const even = computed(() => props.due.every((d) => Math.abs(d.paid - props.due[0].paid) <= 1));
const total = computed(() => props.due.reduce((sum, d) => sum + d.paid, 0));
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">When it is due</CardTitle>
      <CardDescription>{{ !due ? 'Enter a price to see it.' : due.length > 1 ? `${due.length} payments${even ? ` of ${rupees(due[0].paid)}` : ''}` : `The whole price, on ${dayOf(date)}` }}</CardDescription>
    </CardHeader>
    <CardContent v-if="due" class="space-y-1.5">
      <PaymentStrip :date="date" :payments="due" :months="last" :max="Math.max(...due.map((d) => d.paid))" :height="64" />
      <div class="flex justify-between text-xs text-muted-foreground"><span>{{ monthOf(date, 0) }}</span><span v-if="last">{{ monthOf(date, last) }}</span></div>
      <p class="pt-2 text-sm"><span class="text-muted-foreground">In all</span> <span class="font-semibold tabular-nums">{{ rupees(total) }}</span></p>
    </CardContent>
  </Card>
</template>
