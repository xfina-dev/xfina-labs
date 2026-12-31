<script setup>
import { computed } from 'vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from 'xfina-ui';
import PaymentStrip from './PaymentStrip.vue';
import { monthOf, nameOf, rupees } from './comparison.js';

// When each way to pay takes its money, all on one scale. It shows what has been set up, not which is best:
// that is what Run is for.
const props = defineProps({ date: { type: String, required: true }, result: { type: Object, default: null }, setups: { type: Array, required: true } });
const rows = computed(() => props.setups.flatMap((s) => {
  const r = props.result?.setups.find((x) => x.id === s.id);
  if (!r) return [];
  const paid = r.months.filter((m) => m.paid > 0);
  const label = r.repayment ? `${rupees(r.repayment.monthly)}${r.repayment.highest > r.repayment.monthly ? ` to ${rupees(r.repayment.highest)}` : ''} a month` : paid.length > 1 ? `${paid.length} payments` : rupees(paid[0]?.paid ?? 0);
  return [{ id: s.id, name: nameOf(s), label, paid }];
}));
const months = computed(() => Math.max(1, ...rows.value.flatMap((r) => r.paid.map((p) => p.month))));
const max = computed(() => Math.max(1, ...rows.value.flatMap((r) => r.paid.map((p) => p.paid))));
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">When you pay</CardTitle>
      <CardDescription>{{ rows.length ? 'Each bar is one payment. Run to see which leaves you with more.' : 'Nothing to show yet.' }}</CardDescription>
    </CardHeader>
    <CardContent v-if="rows.length" class="space-y-3">
      <div v-for="r in rows" :key="r.id" class="space-y-1">
        <div class="flex justify-between gap-3 text-sm"><span class="min-w-0 truncate" :title="r.name">{{ r.name }}</span><span class="shrink-0 tabular-nums text-muted-foreground">{{ r.label }}</span></div>
        <PaymentStrip :date="date" :payments="r.paid" :months="months" :max="max" />
      </div>
      <div class="flex justify-between text-xs text-muted-foreground"><span>{{ monthOf(date, 0) }}</span><span>{{ monthOf(date, months) }}</span></div>
    </CardContent>
  </Card>
</template>
