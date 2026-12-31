<script setup>
import { computed } from 'vue';
import { monthOf, rupees } from './comparison.js';

// Payments along a line of months: one thin bar each, on a scale shared with whatever is drawn beside it.
const props = defineProps({
  payments: { type: Array, required: true }, // [{ month, paid }]
  months: { type: Number, required: true }, // the last month on the line
  max: { type: Number, required: true }, // the payment that fills the height
  date: { type: String, required: true }, // of the purchase, month 0
  height: { type: Number, default: 32 },
});
const width = computed(() => Math.max(Math.min(70 / (props.months + 1), 4), 0.8));
const bars = computed(() => props.payments.filter((p) => p.paid > 0).map((p) => ({
  ...p, x: (p.month / Math.max(props.months, 1)) * (100 - width.value), h: Math.max((p.paid / props.max) * props.height, 2),
})));
</script>

<template>
  <svg :viewBox="`0 0 100 ${height}`" preserveAspectRatio="none" class="block w-full border-b" :style="{ height: `${height}px` }" aria-hidden="true">
    <rect v-for="b in bars" :key="b.month" class="fill-primary" :x="b.x" :y="height - b.h" :width="width" :height="b.h"><title>{{ monthOf(date, b.month) }}: {{ rupees(b.paid) }}</title></rect>
  </svg>
</template>
