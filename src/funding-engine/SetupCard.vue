<script setup>
import { computed } from 'vue';
import { ChevronDown, Copy, Trash2 } from 'lucide-vue-next';
import { Button, Field, Segmented } from 'xfina-ui';
import { BEFORE_EMIS, INCOME_RANGES, RATE_TYPES, TAX_TYPES, TYPES, borrows, describe, nameOf, usesCard } from './comparison.js';
import { comparison, rules } from './store.js';

// One way to pay: a folded line, or its fields when open. Only the fields its type uses are shown; the rest keep
// their values, so switching type and back loses nothing.
const props = defineProps({
  setup: { type: Object, required: true },
  open: Boolean,
  fixed: Boolean, // the only one of its kind, so it stays
  problem: { type: String, default: undefined }, // why it is left out of the results
});
defineEmits(['toggle', 'copy', 'remove']);

const s = computed(() => props.setup);
const debt = computed(() => borrows(s.value));
// Paying upfront stays that, and borrowing stays borrowing.
const types = computed(() => TYPES.filter((t) => borrows({ type: t.value }) === debt.value));
const examples = computed(() => TAX_TYPES.find((t) => t.value === s.value.taxType).examples);
const heldFor = computed(() => (s.value.taxType === 'other2y' ? 'Held over 2 years' : 'Held over 1 year'));
const KINDS = [{ value: 'noCost', label: 'No-cost' }, { value: 'card', label: 'Charged' }];
// Each fits one line, so that choosing another moves nothing below it.
const KIND_HINTS = {
  noCost: 'Enter the rate: its 18% GST still applies.',
  card: 'Paid in the EMIs, with 18% GST on it.',
};
const RATE_HINTS = {
  fixed: 'The same rate until the loan ends.',
  emi: 'Follows step 3. The loan still ends on time.',
  tenure: 'Follows step 3. It can end up to 10 years late.',
};
const tax = computed(() => rules.incomeRanges.find((r) => r.key === comparison.incomeRange));
// Fields that come and go are placed after those that stay, so that nothing else moves sideways or changes order.
const GRID = 'grid grid-cols-2 items-start gap-4 sm:grid-cols-4';
const FULL = 'flex w-full sm:max-w-md [&>button]:flex-1 [&>button]:px-1.5';
const GROUP = 'text-xs font-semibold uppercase tracking-wide text-muted-foreground';
</script>

<template>
  <div class="rounded-md border transition-colors" :class="open ? 'border-primary' : ''">
    <div class="flex items-center" :class="open ? 'rounded-t-md bg-primary/5' : 'rounded-md hover:bg-muted'">
      <button type="button" class="flex min-w-0 flex-1 items-center gap-3 p-3 text-left" :aria-expanded="open" :aria-controls="`${s.id}-fields`" @click="$emit('toggle')">
        <ChevronDown class="h-4 w-4 shrink-0 text-muted-foreground transition-transform" :class="!open && '-rotate-90'" />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm font-semibold">{{ nameOf(s) }}</span>
          <span v-if="problem" class="block text-xs text-status-critical-text">Left out: {{ problem }}</span>
          <span v-else-if="s.name.trim()" class="block truncate text-xs text-muted-foreground">{{ describe(s) }}</span>
        </span>
      </button>
      <div class="flex shrink-0 pr-1">
        <Button variant="ghost" size="icon" class="h-9 w-9 text-muted-foreground" :aria-label="`Copy ${nameOf(s)}`" title="Copy" @click="$emit('copy')"><Copy class="h-4 w-4" /></Button>
        <Button v-if="!fixed" variant="ghost" size="icon" class="h-9 w-9 text-muted-foreground" :aria-label="`Remove ${nameOf(s)}`" title="Remove" @click="$emit('remove')"><Trash2 class="h-4 w-4" /></Button>
      </div>
    </div>

    <div v-if="open" :id="`${s.id}-fields`" class="space-y-5 border-t p-4">
      <Field v-model="s.name" class="sm:max-w-md" label="Name" :placeholder="describe(s)" maxlength="200" />
      <Segmented v-model="s.type" :options="types" label="Type" :class="[FULL, '[&>button]:whitespace-nowrap [&>button]:px-1 [&>button]:text-xs sm:[&>button]:text-sm']" />

      <!-- The discount is first for every type, so it stays put when the type is changed. -->
      <section class="space-y-3">
        <h4 :class="GROUP">How you pay</h4>
        <div :class="GRID">
          <Field v-model="s.discount" class="col-span-2" label="Discount or instant cashback" type="number" min="0" unit="₹" placeholder="0" />
          <template v-if="debt">
            <Field v-if="s.type === 'emi'" v-model="s.kind" class="col-span-2" label="Interest is" buttons :options="KINDS" :hint="KIND_HINTS[s.kind]" />
            <Field v-else v-model="s.rateType" class="col-span-2" label="Interest is" buttons :options="RATE_TYPES" :hint="RATE_HINTS[s.rateType]" />
            <Field v-model="s.tenure" label="Tenure" type="number" min="1" />
            <Field v-model="s.tenureUnit" label="In" buttons :options="[{ value: 'months', label: 'Months' }, { value: 'years', label: 'Years' }]" />
            <Field v-model="s.rate" label="Bank's interest" type="number" min="0" unit="%" />
            <Field v-model="s.fee" label="Processing fee" type="number" min="0" unit="₹" placeholder="0" />
            <template v-if="s.type === 'loan'">
              <Field v-model="s.moratorium" class="col-span-2" label="Months before EMIs start" type="number" min="0" placeholder="0" hint="Such as until a course ends or a home is ready." />
              <Field v-if="Number(s.moratorium)" v-model="s.beforeEmis" class="col-span-2" label="Interest until then" buttons :options="BEFORE_EMIS" :hint="s.beforeEmis === 'paid' ? 'As pre-EMIs, on what has been drawn so far.' : 'Nothing is paid until the EMIs start.'" />
            </template>
          </template>
          <template v-else>
            <Field v-model="s.via" class="col-span-2" label="Pay by" buttons :options="[{ value: 'bank', label: 'UPI or bank' }, { value: 'card', label: 'Credit card' }]" />
            <template v-if="usesCard(s)">
              <Field v-model="s.reward" label="Card reward" buttons :options="[{ value: 'points', label: 'Points' }, { value: 'percent', label: 'Cashback' }]" />
              <template v-if="s.reward === 'points'">
                <Field v-model="s.points" label="Points" type="number" min="0" />
                <Field v-model="s.perSpend" label="For every" type="number" min="1" unit="₹" />
                <Field v-model="s.pointValue" label="1 point is" type="number" min="0" unit="₹" />
              </template>
              <Field v-else v-model="s.rewardPct" label="Cashback" type="number" min="0" unit="%" />
            </template>
          </template>
        </div>
      </section>

      <section v-if="s.type === 'liquidate'" class="space-y-3">
        <h4 :class="GROUP">What you sell</h4>
        <div :class="GRID">
          <Field v-model="s.taxType" class="col-span-2" label="How it is taxed" :options="TAX_TYPES" :hint="examples" />
          <Field v-model="s.profitPct" label="Profit in it" type="number" min="0" max="100" unit="%" />
          <Field v-if="s.taxType !== 'slab'" v-model="s.longTerm" :label="heldFor" buttons :options="[{ value: 'yes', label: 'Yes' }, { value: 'no', label: 'No' }]" />
          <Field v-model="comparison.incomeRange" class="col-span-2" label="Your yearly income" :options="INCOME_RANGES" hint="The same for every way to pay." />
          <Field v-if="s.taxType === 'equity1y' && s.longTerm === 'yes'" v-model="s.exemptionUsed" label="Exemption used" type="number" min="0" unit="₹" placeholder="0" />
        </div>
        <p class="text-xs text-muted-foreground">Tax on the profit, {{ rules.taxYear }}: long term {{ tax.ltcgRate }}%, equity short term {{ tax.stcgRate }}%, slab rate {{ tax.slabRate }}%. With surcharge and cess, in the 30% slab.</p>
      </section>
    </div>
  </div>
</template>
