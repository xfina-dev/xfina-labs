<script setup>
import { computed, ref } from 'vue';
import { ChevronDown } from 'lucide-vue-next';
import { Card, CardContent, CardDescription, CardHeader, CardTitle, Segmented, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from 'xfina-ui';
import BeforeBorrowing from './BeforeBorrowing.vue';
import LineChart from './LineChart.vue';
import { byYear, isStaged, keptByMonth, leads, monthOf, owedByMonth, period, rupees, scenarios, shortRupees, trueCost, trueCostSaid } from './comparison.js';

// One case: whether to pay upfront or let the bank pay, then one EMI or loan in full. The money it leaves with you is drawn
// against what you still owe, and the sum under it says why it wins or loses. Its payments are listed last, folded.
const props = defineProps({
  run: { type: Object, required: true }, result: { type: Object, required: true }, // one of its runs' results
  growth: { type: Number, required: true }, // the rate its money grows at, a year
  inflation: { type: Number, required: true }, // which of the run's inflation cases to use
  real: { type: Boolean, required: true }, // with that inflation taken out of every amount, or as the money moves
  terms: { type: String, required: true }, // what the rupees are, such as 'in Dec 2026 rupees'
});
const date = computed(() => props.run.comparison.date);
const by = computed(() => monthOf(date.value, props.run.months));
const rate = computed(() => props.run.inflation[props.inflation]?.rate); // undefined if inflation is not known
const today = (list) => list?.[props.inflation] ?? 0;
const at = computed(() => (props.real ? props.inflation : null));

// The best of each side, and the pair being looked at, which starts as those two.
const top = computed(() => scenarios(props.run.comparison, props.result, at.value));
const pickedUpfront = ref(null);
const both = computed(() => scenarios(props.run.comparison, props.result, at.value, pickedUpfront.value));
const upfronts = computed(() => both.value.upfronts);
const choice = computed(() => upfronts.value.length > 1);
const upfront = computed(() => both.value.upfront);
const best = computed(() => top.value.options[0]);
// The headline's two again, if money grows slower or faster than it says.
const otherwise = computed(() => {
  const now = props.run.runs.find((r) => r.result === props.result);
  const others = props.run.runs.filter((r) => r !== now && r.rates?.id === now.rates?.id).map((r) => {
    const { lead } = scenarios(props.run.comparison, r.result, at.value, top.value.upfront.id).options.find((o) => o.id === best.value.id);
    return `${lead ? `${rupees(Math.abs(lead))} ${lead > 0 ? 'ahead' : 'behind'}` : 'level'} at ${r.growth.rate}%`;
  });
  return others.length ? `That is if your money grows ${props.growth}% a year. Borrowing ends up ${others.join(' and ')}.` : '';
});
// The one shown in full: the best, until another is picked.
const picked = ref(null);
const chosen = computed(() => both.value.options.find((r) => r.id === picked.value) ?? both.value.options[0]);
const several = computed(() => both.value.options.length > 1);
const uneven = computed(() => new Set(both.value.options.map((r) => r.repayment.schedule.at(-1).month)).size > 1); // they end at different times
const money = (x) => (x ? `${x < 0 ? '−' : ''}${rupees(Math.abs(x))}` : '–');
const signed = (x) => (x > 0 ? `+${rupees(x)}` : money(x));

// What each really costs a year, for each way interest rates could move: those listed first for each growth rate are one for
// each. Every way to pay is worked out together, so the loans share that work.
const costs = computed(() => {
  const { runs, work } = props.run, cases = runs.filter((r) => r.growth.id === runs[0].growth.id), done = new Map();
  const grown = (growth, i) => { const key = `${growth} ${i}`; if (!done.has(key)) done.set(key, work(growth, i)); return done.get(key); };
  const { upfront: behind, options } = scenarios(props.run.comparison, runs[0].result, null, upfront.value.id);
  return { cases: cases.map((r) => r.rates?.id), of: Object.fromEntries(options.map((r) => [r.id, leads({ at: grown, cases: cases.length, ahead: r.id, behind: behind.id, inflation: null })])) };
});
const rateCase = computed(() => Math.max(0, costs.value.cases.indexOf(props.run.runs.find((r) => r.result === props.result)?.rates?.id)));
const costOf = (r) => trueCost(costs.value.of[r.id][rateCase.value]);
const costSaid = computed(() => trueCostSaid(costs.value.of[chosen.value.id], rateCase.value, chosen.value.name, choice.value ? upfront.value.name : ''));

const chart = computed(() => {
  const pair = { upfront: upfront.value, option: chosen.value, inflation: at.value };
  const kept = keptByMonth(pair), lead = chosen.value.lead;
  const out = kept.findIndex((v) => v < -1), end = Math.abs(lead);
  return {
    said: lead >= 0 ? `By ${by.value} the bank is paid back and ${rupees(end)} is still with you.`
      : out > 0 ? `Your money runs out in ${monthOf(date.value, out)}, before the bank is paid back. You end up ${rupees(end)} short.` : `You end up ${rupees(end)} short.`,
    points: kept.map((_, m) => monthOf(date.value, m)),
    lines: [{ name: 'Money still with you', values: kept, color: 1 }, { name: 'What you still owe the bank', values: owedByMonth(pair), color: 2, dash: '10 5' }],
  };
});

// What each pays, line by line. A row that is zero for both says nothing, so it is left out. Real leaves out what the bill is
// made of: a loan pays the price back over years, so the price itself would differ from paying upfront.
const sides = computed(() => [upfront.value, chosen.value]);
const lines = computed(() => [
  ...(props.real ? [] : [
    ['Price after discount', (r) => r.lines.principal], ['Interest', (r) => r.lines.interest], ['GST on interest', (r) => r.lines.interestGst], ['Fee with GST', (r) => r.lines.feeWithGst],
    ['Tax on the sale', (r) => r.lines.taxOnSale], ['Card reward', (r) => -r.lines.reward],
  ]),
  ['You pay', (r) => r.paid, true],
].map(([label, of, bold]) => ({ label, bold, values: sides.value.map(of) })).filter((l) => l.values.some(Boolean)));
const noCost = computed(() => !props.real && chosen.value.setup.type === 'emi' && chosen.value.setup.kind === 'noCost' && chosen.value.lines.interest);
const unfolded = ref(false);

const agreed = (s) => Math.round(Number(s.tenure) * (s.tenureUnit === 'years' ? 12 : 1));
const total = (key, list) => list.reduce((sum, r) => sum + (r[key] ?? 0), 0);
// Whether its EMI moved, up or down.
const floats = computed(() => {
  const emis = chosen.value.repayment.schedule.slice(0, -1).map((r) => r.emi);
  return emis.length > 0 && Math.max(...emis) !== Math.min(...emis);
});
const facts = computed(() => {
  const { repayment, lines: l, setup } = chosen.value;
  // The EMI is always what the bank charges, and what it adds to the loan is part of that.
  const grown = repayment.interestAdded > 0 && !props.real, billed = props.real ? ', as billed' : '';
  return [
    [`${floats.value ? 'First EMI' : 'Monthly EMI'}${billed}`, rupees(repayment.monthly)],
    ...(floats.value ? [[`Highest EMI${billed}`, rupees(repayment.highest)]] : []),
    ...(repayment.schedule.length !== agreed(setup) ? [['EMIs last', `${period(repayment.schedule.length)}, not ${period(agreed(setup))}`]] : []),
    ['Interest in all', rupees(props.real ? total('interest', rows.value) : l.interest)],
    ...(repayment.interestPaidBefore ? [['Paid as pre-EMIs', rupees(props.real ? total('interest', rows.value.filter((r) => r.month < repayment.schedule[0].month)) : repayment.interestPaidBefore)]] : []),
    ...(grown ? [['Added before EMIs start', rupees(repayment.interestAdded)], ['Owed when they start', rupees(repayment.owed)]] : []),
  ];
});

const billed = computed(() => {
  const emi = new Map(chosen.value.repayment.schedule.map((r) => [r.month, r]));
  // A pre-EMI is all interest.
  const { interestPaidBefore, schedule } = chosen.value.repayment;
  const preEmi = (m) => interestPaidBefore && m.month > 0 && m.month < schedule[0].month;
  return chosen.value.months.map((m) => {
    const { principal, interest, gst, outstanding } = preEmi(m) ? { interest: m.paid } : emi.get(m.month) ?? {};
    return { key: m.month, month: m.month, label: monthOf(date.value, m.month), paid: m.paid, today: today(m.paidInTodaysPrices), principal, interest, gst, owed: outstanding };
  });
});
const rows = computed(() => (props.real ? billed.value.map((r) => {
  const real = (x) => x && r.paid && (x * r.today) / r.paid; // a month's amounts all lose the same share
  return { ...r, paid: r.today, principal: real(r.principal), interest: real(r.interest), gst: real(r.gst), owed: real(r.owed) };
}) : billed.value));
const hasGst = computed(() => rows.value.some((r) => r.gst));
const long = computed(() => rows.value.length > 24);
const span = ref('years');
const listed = computed(() => (long.value && span.value === 'years' ? byYear(date.value, rows.value) : rows.value));

// How the EMI feels as prices rise. A few months are too short to show it, and the last EMI can be a small remainder.
const burden = computed(() => {
  const emis = billed.value.filter((r) => r.month > 0);
  if (rate.value === undefined || emis.length < 12) return null;
  const end = emis.at(-2);
  return {
    said: `The ${rupees(end.paid)} you pay in ${end.label} will feel like ${rupees(end.today)} does in ${monthOf(date.value, 0)}, if prices rise ${rate.value}% a year.`,
    points: emis.map((r) => r.label),
    lines: [{ name: 'What you pay', values: emis.map((r) => r.paid), color: 1, faint: props.real }, { name: `In ${monthOf(date.value, 0)} rupees`, values: emis.map((r) => r.today), color: 2, dash: '10 5', faint: !props.real }],
  };
});
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardDescription>{{ best.lead > 0 ? 'Let the bank pay' : 'You are better off if you' }}</CardDescription>
      <CardTitle class="text-xl" aria-live="polite">{{ best.lead > 0 ? best.name : best.lead ? `Pay upfront${choice ? `: ${top.upfront.name}` : ''}` : 'Pay either way' }}</CardTitle>
      <p v-if="best.lead" class="pt-1 text-3xl font-semibold">{{ rupees(Math.abs(best.lead)) }} <span class="block text-sm font-normal text-muted-foreground sm:inline">more by {{ by }} than {{ best.lead > 0 ? `paying upfront${choice ? ` with ${top.upfront.name}` : ''}` : `with ${best.name}` }}, {{ terms }}</span></p>
      <p v-if="otherwise" class="text-sm font-semibold">{{ otherwise }}</p>
      <p class="text-sm">{{ costSaid }}</p>
      <p v-if="best.lead > 0" class="text-sm">Only if you already have this money, keep it invested and can pay the EMI from your income.</p>
    </CardHeader>
    <CardContent v-if="several || choice" class="space-y-6">
      <div v-if="choice">
        <Table class="[&_td]:px-1 [&_td]:py-2.5 [&_th]:px-1 sm:[&_td]:px-2 sm:[&_th]:px-2">
          <TableHeader>
            <TableRow class="hover:bg-transparent"><TableHead>If you pay upfront</TableHead><TableHead class="text-right">You pay</TableHead><TableHead class="text-right">Behind the best</TableHead></TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="r in upfronts" :key="r.id" class="cursor-pointer [&_td:not(:first-child)]:whitespace-nowrap [&_td:not(:first-child)]:text-right [&_td]:tabular-nums" :class="upfront.id === r.id && 'bg-primary/5'" @click="pickedUpfront = r.id">
              <TableCell><button type="button" class="text-left hover:underline" :class="upfront.id === r.id && 'font-semibold'" :aria-pressed="upfront.id === r.id" title="Compare borrowing with it">{{ r.name }}</button></TableCell>
              <TableCell>{{ rupees(r.paid) }}</TableCell><TableCell class="font-semibold">{{ r.behind ? rupees(r.behind) : 'Best' }}</TableCell>
            </TableRow>
          </TableBody>
        </Table>
        <p class="pt-3 text-xs text-muted-foreground">Borrowing is compared with {{ upfront.name }}. Pick another to compare with that.</p>
      </div>
      <div v-if="several">
      <Table class="sm:min-w-[40rem] [&_td]:px-1 [&_td]:py-2.5 [&_th]:px-1 sm:[&_td]:px-2 sm:[&_th]:px-2">
        <TableHeader>
          <TableRow class="hover:bg-transparent">
            <TableHead>If the bank pays</TableHead><TableHead class="text-right">{{ real ? 'EMI, as billed' : 'EMI' }}</TableHead><TableHead class="text-right">True cost a year</TableHead><TableHead class="text-right max-sm:hidden">Your money earns</TableHead><TableHead class="text-right max-sm:hidden">You pay extra</TableHead><TableHead class="text-right">You end up ahead</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="r in both.options" :key="r.id" class="cursor-pointer [&_td:not(:first-child)]:whitespace-nowrap [&_td:not(:first-child)]:text-right [&_td]:tabular-nums" :class="chosen.id === r.id && 'bg-primary/5'" @click="picked = r.id">
            <TableCell><button type="button" class="text-left hover:underline" :class="chosen.id === r.id && 'font-semibold'" :aria-pressed="chosen.id === r.id" title="Show it below">{{ r.name }}</button></TableCell>
            <TableCell>{{ rupees(r.repayment.monthly) }}</TableCell><TableCell>{{ costOf(r) }}</TableCell><TableCell class="max-sm:hidden">{{ money(r.earned) }}</TableCell><TableCell class="max-sm:hidden">{{ money(r.extra) }}</TableCell>
            <TableCell class="font-semibold">{{ money(r.lead) }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <p class="pt-3 text-xs text-muted-foreground">True cost a year counts interest, fees, GST and any discount or reward you miss by not paying upfront.</p>
      <p v-if="uneven" class="pt-1 text-xs text-muted-foreground">All measured in {{ by }}. Money left when a shorter loan ends keeps growing until then.</p>
      </div>
    </CardContent>
  </Card>

  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">{{ choice ? upfront.name : 'Pay upfront' }} vs {{ chosen.name }}</CardTitle>
      <CardDescription>What each one does to your money, {{ terms }}.</CardDescription>
    </CardHeader>
    <CardContent class="space-y-5">
      <div class="grid gap-4 text-sm sm:grid-cols-2">
        <div class="space-y-1 rounded-md border p-4" :class="chosen.lead < 0 && 'border-primary bg-primary/5'">
          <h4 class="font-semibold">You pay upfront</h4>
          <p>{{ rupees(upfront.paid) }} leaves you {{ isStaged(run.comparison) ? 'as each payment falls due' : upfront.months[0].month ? 'when the card bill is due' : 'on day one' }}.</p>
          <p>You owe nothing, and keep nothing.</p>
        </div>
        <div class="space-y-1 rounded-md border p-4" :class="chosen.lead > 0 && 'border-primary bg-primary/5'">
          <h4 class="font-semibold">The bank pays, you pay the bank back</h4>
          <p>{{ rupees(upfront.paid) }} stays with you, growing at {{ growth }}% a year{{ real ? ', before inflation' : '' }}.</p>
          <p>{{ rupees(chosen.repayment.monthly) }} leaves you every month{{ chosen.repayment.schedule[0].month > 1 ? `, from ${monthOf(date, chosen.repayment.schedule[0].month)}` : '' }}{{ real ? ', as billed' : '' }}.{{ chosen.repayment.interestPaidBefore ? ' Until then, only interest.' : '' }}</p>
        </div>
      </div>
      <p class="text-sm font-semibold" aria-live="polite">{{ chart.said }}</p>
      <LineChart gap :points="chart.points" :lines="chart.lines" :format="shortRupees" :exact="money" :label="`The money still with you and what you still owe the bank, month by month. ${chart.said}`" />
      <dl class="grid gap-3 sm:grid-cols-3 [&>div]:rounded-md [&>div]:p-4 [&_dd]:text-xl [&_dd]:font-semibold [&_dd]:tabular-nums [&_dt]:text-xs">
        <div class="bg-muted"><dt class="text-muted-foreground">Your money earns</dt><dd>{{ signed(chosen.earned) }}</dd></div>
        <div class="bg-muted"><dt class="text-muted-foreground">{{ chosen.extra < 0 ? 'You pay less than upfront' : 'You pay extra to the bank' }}</dt><dd>{{ signed(-chosen.extra) }}</dd></div>
        <div class="bg-primary/10"><dt class="text-muted-foreground">{{ chosen.lead < 0 ? 'You end up behind' : 'You end up ahead' }}</dt><dd>{{ money(chosen.lead) }}</dd></div>
      </dl>
      <p class="text-xs text-muted-foreground">What you pay counts interest, fees, GST, discounts, card rewards and any tax on what you sell.</p>
    </CardContent>
  </Card>

  <BeforeBorrowing />

  <Card class="bg-card border-border shadow-sm">
    <button type="button" class="flex w-full items-center gap-3 p-6 text-left" :aria-expanded="unfolded" @click="unfolded = !unfolded">
      <span class="min-w-0 flex-1"><span class="block text-xl font-semibold tracking-tight">Every payment</span><span class="block text-sm text-muted-foreground">{{ chosen.name }}, {{ long ? 'year by year' : 'month by month' }}, and what is in it.</span></span>
      <ChevronDown class="h-4 w-4 shrink-0 text-muted-foreground transition-transform" :class="!unfolded && '-rotate-90'" />
    </button>
    <CardContent v-if="unfolded" class="space-y-6">
      <div>
        <Table class="[&_td]:px-2 [&_td]:py-2 [&_th]:px-2">
          <TableHeader>
            <TableRow class="hover:bg-transparent"><TableHead><span class="sr-only">Line</span></TableHead><TableHead class="text-right">{{ choice ? upfront.name : 'Upfront' }}</TableHead><TableHead class="text-right">{{ chosen.name }}</TableHead></TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="(l, k) in lines" :key="l.label" :class="l.bold && 'font-semibold'">
              <TableCell>{{ l.label }}<sup v-if="!k && noCost">*</sup></TableCell>
              <TableCell v-for="(v, i) in l.values" :key="i" class="whitespace-nowrap text-right tabular-nums">{{ money(v) }}</TableCell>
            </TableRow>
          </TableBody>
        </Table>
        <p v-if="real" class="pt-3 text-xs text-muted-foreground">With prices rising {{ rate }}% a year. Nominal shows the interest and fees apart.</p>
        <p v-if="noCost" class="pt-3 text-xs text-muted-foreground">* For a no-cost EMI, also after the interest the bank gives back. The interest line then adds it again.</p>
      </div>
      <dl class="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <div v-for="[label, value] in facts" :key="label"><dt class="text-xs text-muted-foreground">{{ label }}</dt><dd class="font-semibold tabular-nums">{{ value }}</dd></div>
      </dl>
      <div v-if="burden" class="space-y-3">
        <p class="text-sm">{{ burden.said }}</p>
        <LineChart :points="burden.points" :lines="burden.lines" :format="shortRupees" :exact="rupees" :label="`Each payment, and what it is worth once inflation is taken out. ${burden.said}`" />
      </div>
      <Segmented v-if="long" v-model="span" :options="[{ value: 'years', label: 'Yearly' }, { value: 'months', label: 'Monthly' }]" label="How the payments are listed" />
      <Table container-class="max-h-96" class="[&_td]:px-2 [&_td]:py-2 [&_th]:h-10 [&_th]:px-2">
        <TableHeader class="sticky top-0 z-10 bg-card shadow-[inset_0_-1px_0_hsl(var(--border))]">
          <TableRow class="hover:bg-transparent">
            <TableHead>{{ long && span === 'years' ? 'Year' : 'Month' }}</TableHead>
            <TableHead class="text-right">Principal</TableHead><TableHead class="text-right">Interest</TableHead><TableHead v-if="hasGst" class="text-right">GST</TableHead>
            <TableHead class="text-right">You pay</TableHead>
            <TableHead class="text-right">Still owed</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="r in listed" :key="r.key" class="[&_td:not(:first-child)]:whitespace-nowrap [&_td:not(:first-child)]:text-right [&_td]:tabular-nums">
            <TableCell class="whitespace-nowrap">{{ r.label }}</TableCell>
            <TableCell>{{ money(r.principal) }}</TableCell><TableCell>{{ money(r.interest) }}</TableCell><TableCell v-if="hasGst">{{ money(r.gst) }}</TableCell>
            <TableCell class="font-medium">{{ rupees(r.paid) }}</TableCell>
            <TableCell>{{ r.owed == null ? '–' : rupees(r.owed) }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <p v-if="chosen.lines.feeWithGst" class="text-xs text-muted-foreground">You pay includes the processing fee with GST, {{ rupees(chosen.lines.feeWithGst) }}, in its first month.</p>
    </CardContent>
  </Card>
</template>
