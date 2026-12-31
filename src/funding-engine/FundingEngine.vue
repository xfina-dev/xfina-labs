<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  Button, Card, CardContent, CardDescription, CardHeader, CardTitle, CopyField,
  Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, FeedbackCard, Field, MoneyInput, Segmented,
} from 'xfina-ui';
import { ChartLine, ChevronDown, Play, Plus, Share2, Undo2 } from 'lucide-vue-next';
import logo from 'xfina-ui/logo.svg';
import AppShell from '@/components/AppShell.vue';
import SetupCard from './SetupCard.vue';
import StagesEditor from './StagesEditor.vue';
import PurchaseChart from './PurchaseChart.vue';
import WaysChart from './WaysChart.vue';
import InflationCard from './InflationCard.vue';
import RatesCard from './RatesCard.vue';
import OutlookChart from './OutlookChart.vue';
import RunHistory from './RunHistory.vue';
import Results from './Results.vue';
import { EXAMPLES, PAID, dayOf, equalStages, monthOf, growthCases, inflationCases, isFloating, isStaged, middleOf, nameOf, rateCases, ratePath, rupees, stageCount, borrows } from './comparison.js';
import { toHash } from './share.js';
import {
  addSetup, addUpfront, blocked, canUndo, changed, comparison as c, copySetup, hasOwn, keepShared, leaveShared, linkError, open, outcome,
  removeSetup, rules, run, runNow, runs, shared, showExample, steps, tab, undoReplace, unit, usualInflation,
} from './store.js';

// The page follows Portfolio Engine: numbered steps, each with its inputs on the left (two thirds) and a picture of
// them on the right, then Run, then what that run came to.
const leftOut = (list) => list.filter((x) => outcome.value.problems[x.id]).length;
const left = computed(() => leftOut(c.setups));
// What could happen later, as cases. An unfinished one has none: its card says why.
const casesOf = (work) => { try { return work(); } catch { return []; } };
const months = computed(() => outcome.value.months ?? 12);
// Interest rates matter only to a floating bank loan, so without one they are neither asked for nor mentioned.
const floating = computed(() => c.setups.some(isFloating));
const outlook = computed(() => ({
  growth: casesOf(() => growthCases(c.growth)), inflation: casesOf(() => inflationCases(c.inflation, months.value)), rates: floating.value ? casesOf(() => rateCases(c.rates, months.value)) : [],
}));
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
const equal = computed(() => equalStages(c));
const priceOf = (x) => `${rupees(x.price)}${isStaged(x) ? ` in ${stageCount(x)} payments` : ''}${x.date && `, ${isStaged(x) ? 'from' : 'on'} ${dayOf(x.date)}`}`;

// The two sides, whatever order they were added in.
const upfronts = computed(() => c.setups.filter((s) => !borrows(s))), loans = computed(() => c.setups.filter(borrows));
const comparedIn = ({ setups }) => {
  const n = setups.filter(borrows).length, u = setups.length - n;
  return `${u > 1 ? `${u} ways to pay upfront` : 'upfront'} or ${plural(n, 'way to borrow', 'ways to borrow')}`;
};
const STEPS = [{ id: 'purchase', label: 'Purchase' }, { id: 'ways', label: 'Ways to pay' }, { id: 'outlook', label: 'Future rates' }];
// What a folded step shows: its problem if it has one, else what it is set to.
const summary = computed(() => ({
  purchase: priceOf(c),
  ways: `Upfront: ${upfronts.value.map(nameOf).join(', ')} | Bank pays: ${loans.value.map(nameOf).join(', ') || 'none yet'}`,
  outlook: `Growth ${c.growth.min}% to ${c.growth.max}%, inflation ${c.inflation.from === 'own' ? `${c.inflation.min}% to ${c.inflation.max}%` : 'from the past'}${floating.value ? `, repo rate: ${{ all: 'from the past', from: `as from ${monthOf(`${c.rates.follow}-01`, 0)}`, own: 'custom changes' }[ratePath(c.rates)]}` : ''}`,
}));
const problem = computed(() => {
  const some = (n) => (n ? `${n} left out, with something to fix` : '');
  return { purchase: outcome.value.error, ways: some(left.value), outlook: outcome.value.problems.growth || outcome.value.problems.inflation || (floating.value && outcome.value.problems.rates) };
});

const status = computed(() => {
  if (blocked.value) return `${blocked.value}.`;
  if (!changed.value.any) return 'Nothing changed since the last run.';
  const skipped = left.value ? `${plural(left.value, 'way to pay', 'ways to pay')} with something to fix will be left out.` : '';
  return [run.value && 'Settings changed since the last run.', skipped].filter(Boolean).join(' ');
});
// The case shown: the middle of everything, until another is picked.
const picked = ref(null), pickedInflation = ref(null);
watch(() => run.value?.id, () => { picked.value = pickedInflation.value = null; });
const shown = computed(() => run.value.runs.find((r) => r.id === picked.value) ?? middleOf(run.value.runs));
const inflationAt = computed(() => pickedInflation.value ?? usualInflation(run.value));
// Real needs inflation, which a run may lack. History lists many runs, so there it is always there to pick.
const noReal = computed(() => tab.value === 'result' && !run.value?.inflation.length);
const real = computed(() => unit.value === 'Real' && !noReal.value);
const realAt = computed(() => (real.value ? inflationAt.value : null));
const terms = computed(() => `in ${monthOf(run.value.comparison.date, real.value ? 0 : run.value.months)} rupees`);
const meaning = computed(() => {
  if (!real.value) return noReal.value ? 'inflation is not known' : 'in rupees of the day';
  return tab.value === 'history' ? 'in payment date rupees' : terms.value;
});
// What can differ between the cases, each picked on its own.
const casesOfRun = computed(() => {
  if (!run.value) return []; // the latest is still being opened
  const distinct = (key) => [...new Map(run.value.runs.filter((r) => r[key]).map((r) => [r[key].id, r[key]])).values()];
  const pick = (growth, rates) => { picked.value = run.value.runs.find((r) => r.growth.id === growth && r.rates?.id === rates).id; };
  const named = (list) => list.map((o) => ({ value: o.id, label: o.rate == null ? o.label : `${o.rate}%` }));
  const { growth, rates } = shown.value;
  return [
    { label: 'Growth', options: named(distinct('growth')), at: growth.id, pick: (id) => pick(id, rates?.id) },
    { label: 'Repo rate', options: named(distinct('rates')), at: rates?.id, pick: (id) => pick(growth.id, id) },
    { label: 'Inflation', options: named(run.value.inflation), at: run.value.inflation[inflationAt.value]?.id, off: !real.value, pick: (id) => { pickedInflation.value = run.value.inflation.findIndex((o) => o.id === id); } },
  ].filter((x) => x.options.length > 1);
});
const results = ref(null);
// Once the bar is pinned, the page's own header is out of view, so the bar says which tool this is.
const bar = ref(null), pinned = ref(false);
const onScroll = () => { pinned.value = (bar.value?.getBoundingClientRect().top ?? 1) <= 0; };
onMounted(() => window.addEventListener('scroll', onScroll, { passive: true }));
onBeforeUnmount(() => window.removeEventListener('scroll', onScroll));
async function runAndShow() {
  runNow();
  await nextTick();
  results.value.scrollIntoView({ behavior: 'smooth' });
}

// What is shared is the run on screen, so the link opens on the same results.
const sharing = ref(false);
const link = ref('');
async function share() {
  link.value = `${location.origin}${location.pathname}${await toHash(run.value.comparison)}`;
  sharing.value = true;
}
</script>

<template>
  <AppShell tool="/funding-engine/">
    <template #tagline>
      Pay upfront, or let the bank pay and pay it back slowly? See which leaves you with more.<br />
      Everything runs in your browser, and nothing is uploaded.
    </template>

    <p v-if="linkError" role="alert" class="rounded-md border border-status-critical/50 bg-status-critical/10 px-4 py-3 text-sm">{{ linkError }}</p>
    <div v-if="shared" class="flex flex-wrap items-center gap-3 rounded-md border border-primary/50 bg-primary/5 px-4 py-2 text-sm">
      <p class="min-w-0 flex-1 basis-64">You are viewing a shared comparison. {{ hasOwn ? 'Yours is safe: nothing here is saved unless you keep it.' : 'It is not saved unless you keep it.' }}</p>
      <Button variant="outline" size="sm" @click="leaveShared">{{ hasOwn ? 'Back to mine' : 'Close it' }}</Button>
      <Button size="sm" @click="keepShared">{{ hasOwn ? 'Replace mine with this' : 'Keep this' }}</Button>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <div class="flex min-w-0 flex-1 flex-wrap items-center gap-2 text-sm">
        <span class="w-full text-muted-foreground sm:w-auto">Start from an example:</span>
        <template v-for="(e, i) in EXAMPLES" :key="e.id">
          <span v-if="e.group && e.group !== EXAMPLES[i - 1]?.group" class="w-full text-muted-foreground sm:ml-2 sm:w-auto">{{ e.group }}:</span>
          <Button variant="outline" size="sm" @click="showExample(e)">{{ e.label }}</Button>
        </template>
        <Button v-if="canUndo" variant="ghost" size="sm" @click="undoReplace"><Undo2 class="mr-2 h-4 w-4" />Undo</Button>
      </div>
    </div>

    <section v-for="(step, i) in STEPS" :id="step.id" :key="step.id" :class="steps[step.id] && 'space-y-4'">
      <h2>
        <button
          type="button" class="group flex w-full items-center gap-3 text-left" :aria-expanded="steps[step.id]" :aria-controls="`${step.id}-body`"
          :title="steps[step.id] ? 'Fold this step' : 'Open this step'" @click="steps[step.id] = !steps[step.id]"
        >
          <span class="inline-grid h-6 w-6 shrink-0 place-items-center rounded-full bg-muted text-xs font-semibold">{{ i + 1 }}</span>
          <span class="shrink-0 text-sm font-semibold uppercase tracking-wide text-muted-foreground group-hover:text-foreground">{{ step.label }}</span>
          <span v-if="changed[step.id]" class="shrink-0 rounded bg-status-warning/20 px-1.5 py-0.5 text-xs font-medium text-status-warning-text" title="Different from the last run">Changed</span>
          <span v-if="!steps[step.id]" class="min-w-0 truncate text-sm" :class="problem[step.id] ? 'font-medium text-status-critical-text' : 'text-foreground'">{{ problem[step.id] || summary[step.id] }}</span>
          <span class="h-px min-w-6 flex-1 bg-border" />
          <ChevronDown class="h-4 w-4 shrink-0 text-muted-foreground transition-transform group-hover:text-foreground" :class="!steps[step.id] && '-rotate-90'" />
        </button>
      </h2>

      <div v-show="steps[step.id]" :id="`${step.id}-body`" class="grid items-start gap-8 lg:grid-cols-[2fr_1fr] [&>*]:min-w-0">
        <template v-if="step.id === 'purchase'">
          <Card class="bg-card border-border shadow-sm">
            <CardHeader class="pb-4">
              <CardTitle class="text-xl">What are you paying for?</CardTitle>
              <CardDescription>The price before any discount.</CardDescription>
            </CardHeader>
            <CardContent class="space-y-4">
              <div class="grid items-start gap-4 sm:grid-cols-2">
                <MoneyInput v-model="c.price" label="Price" />
                <Field v-model="c.date" :label="isStaged(c) ? 'First payment date' : 'Payment date'" type="date" hint="Real results are in the rupees of this day." />
              </div>
              <Segmented v-model="c.paid" :options="PAID" label="When the price is due" class="flex w-full sm:max-w-md [&>button]:flex-1 [&>button]:whitespace-nowrap [&>button]:px-1 [&>button]:text-xs sm:[&>button]:text-sm" />
              <template v-if="c.paid === 'stages'">
                <div class="grid grid-cols-2 gap-4 sm:max-w-md">
                  <Field v-model="c.stageCount" label="Equal payments" type="number" min="1" />
                  <Field v-model="c.stageEvery" label="Months between" type="number" min="1" />
                  <p class="col-span-2 -mt-1 text-xs text-muted-foreground">Such as one fee per semester.</p>
                </div>
                <StagesEditor v-if="equal.length" fixed :stages="equal" :price="c.price" :date="c.date" />
              </template>
              <StagesEditor v-else-if="c.paid === 'own'" :stages="c.stages" :price="c.price" :date="c.date" />
              <p v-if="problem.purchase" class="text-sm text-status-critical-text">{{ problem.purchase }}.</p>
            </CardContent>
          </Card>
          <PurchaseChart :date="c.date" :due="outcome.due" />
        </template>

        <template v-else-if="step.id === 'ways'">
          <div class="space-y-8">
            <Card class="bg-card border-border shadow-sm">
              <CardHeader class="pb-4">
                <CardTitle class="text-xl">I pay upfront</CardTitle>
                <CardDescription>From your cash flow, such as salary, or by selling investments. Add more than one to compare them.</CardDescription>
              </CardHeader>
              <CardContent class="space-y-3">
                <SetupCard
                  v-for="s in upfronts" :key="s.id" :setup="s" :fixed="upfronts.length === 1" :open="open === s.id" :problem="outcome.problems[s.id]"
                  @toggle="open = open === s.id ? null : s.id" @copy="copySetup(s)" @remove="removeSetup(s)"
                />
                <Button variant="outline" class="w-full" @click="addUpfront"><Plus class="mr-2 h-4 w-4" />Add a way to pay upfront</Button>
              </CardContent>
            </Card>
          <Card class="bg-card border-border shadow-sm">
            <CardHeader class="pb-4">
              <CardTitle class="text-xl">The bank pays, I pay the bank back</CardTitle>
              <CardDescription>A card EMI or a loan. Add more than one to compare them.</CardDescription>
            </CardHeader>
            <CardContent class="space-y-3">
              <SetupCard
                v-for="s in loans" :key="s.id" :setup="s" :open="open === s.id" :problem="outcome.problems[s.id]"
                @toggle="open = open === s.id ? null : s.id" @copy="copySetup(s)" @remove="removeSetup(s)"
              />
              <Button variant="outline" class="w-full" @click="addSetup"><Plus class="mr-2 h-4 w-4" />Add an EMI or loan</Button>
            </CardContent>
          </Card>
          </div>
          <WaysChart :date="c.date" :result="middleOf(outcome.runs)?.result" :setups="[...upfronts, ...loans]" />
        </template>

        <template v-else>
          <div class="space-y-8">
            <Card class="bg-card border-border shadow-sm">
              <CardHeader class="pb-4">
                <CardTitle class="text-xl">How fast could your money grow?</CardTitle>
                <CardDescription>The yearly return (XIRR) on your investments.</CardDescription>
              </CardHeader>
              <CardContent class="space-y-4">
                <div class="grid grid-cols-2 gap-4">
                  <Field v-model="c.growth.min" label="Lowest" type="number" min="0" max="50" unit="%" />
                  <Field v-model="c.growth.max" label="Highest" type="number" min="0" max="50" unit="%" />
                </div>
                <p v-if="outcome.problems.growth" class="text-sm text-status-critical-text">{{ outcome.problems.growth }}.</p>
              </CardContent>
            </Card>
            <InflationCard :inflation="c.inflation" :months="outcome.months" :problem="outcome.problems.inflation" />
            <RatesCard v-if="floating" :rates="c.rates" :cases="outlook.rates" :date="c.date" :months="months" :problem="outcome.problems.rates" />
          </div>
          <OutlookChart v-bind="outlook" />
        </template>
      </div>
    </section>

    <div class="flex flex-wrap items-center justify-end gap-x-4 gap-y-2">
      <p class="min-w-0 flex-1 text-sm sm:text-right" :class="blocked ? 'text-status-critical-text' : 'text-muted-foreground'">{{ status }}</p>
      <Button size="lg" class="w-44 shrink-0" :disabled="!!blocked || !changed.any" :title="blocked || (changed.any ? 'Compare the ways to pay' : 'Change a setting above to run again')" @click="runAndShow"><Play class="mr-2 h-4 w-4" />Run</Button>
    </div>

    <template v-if="run || runs.length">
      <hr class="border-border" />
      <section id="results" ref="results" class="scroll-mt-8 space-y-4">
        <div class="flex flex-wrap items-center gap-3">
          <h2 class="flex min-w-0 flex-1 basis-64 items-center gap-3">
            <span class="inline-grid h-6 w-6 shrink-0 place-items-center rounded-full bg-muted"><ChartLine class="h-3.5 w-3.5" /></span>
            <span class="shrink-0 text-sm font-semibold uppercase tracking-wide text-muted-foreground">Results</span>
            <span v-if="run && tab === 'result'" class="min-w-0 truncate text-sm">{{ priceOf(run.comparison) }} · {{ comparedIn(run.comparison) }}</span>
          </h2>
          <Segmented v-model="tab" :options="[{ value: 'result', label: 'Result' }, { value: 'history', label: `History (${runs.length})` }]" label="Results" />
          <Button variant="outline" :disabled="!run" @click="share"><Share2 class="mr-2 h-4 w-4" />Share</Button>
        </div>
        <!-- Stays in view while the results scroll, as it changes everything below: one row, or two on a small screen -->
        <div ref="bar" class="sticky top-0 z-20 -mx-2 flex flex-wrap items-center gap-x-6 gap-y-2 border-b bg-background/95 px-2 py-2 backdrop-blur" :class="!pinned && 'border-transparent'">
          <div class="flex h-9 min-w-0 flex-1 items-center gap-2 text-sm leading-tight">
            <template v-if="pinned">
              <img :src="logo" alt="" class="h-7 w-7 shrink-0" />
              <p class="min-w-0"><span class="block truncate text-xs text-muted-foreground">Xfina Labs</span><span class="block truncate font-semibold">Funding Engine</span></p>
            </template>
            <p v-else class="min-w-0"><span class="block font-semibold">{{ real ? 'Real' : 'Nominal' }}</span><span class="block truncate text-xs text-muted-foreground">{{ meaning }}</span></p>
          </div>
          <div v-if="tab === 'result' && casesOfRun.length" class="order-last grid w-full gap-x-2 lg:order-none lg:flex lg:w-auto lg:gap-x-5" :style="{ gridTemplateColumns: `repeat(${casesOfRun.length}, minmax(0, 1fr))` }">
            <Field
              v-for="x in casesOfRun" :key="x.label" :label="x.label" buttons :model-value="x.at" :options="x.options" :disabled="x.off"
              class="space-y-1 max-sm:[&_button]:!px-0 max-sm:[&_button]:!text-[11px] lg:flex lg:items-center lg:gap-2 lg:space-y-0 [&>label]:whitespace-nowrap [&>label]:text-xs" @update:model-value="x.pick"
            />
          </div>
          <Segmented :model-value="real ? 'Real' : 'Nominal'" :options="['Nominal', 'Real']" :disabled="noReal ? ['Real'] : []" variant="primary" label="Units for every amount in Results" class="shrink-0" :title="`${real ? 'Real' : 'Nominal'}: ${meaning}`" @update:model-value="unit = $event" />
        </div>
        <RunHistory v-if="tab === 'history'" />
        <p v-else-if="run && !run.pair" class="text-sm text-muted-foreground">This run has no EMI or loan to compare with paying upfront.</p>
        <div v-else-if="run" class="space-y-8">
          <Results :key="run.id" :run="run" :result="shown.result" :growth="shown.growth.rate" :inflation="inflationAt" :real="real" :terms="terms" />
        </div>
      </section>
    </template>

    <p class="text-xs text-muted-foreground">
      For study, not financial or tax advice. Returns are not guaranteed, and bank terms and tax rules change: tax rates were checked in {{ rules.checked }}.
      Payments come from your income, so your investments are not sold or taxed, except what you liquidate. A card bill is paid a month later. Card EMI interest, even if no-cost, and every processing fee carry 18% GST. Income tax deductions on home and education loans are not counted.
    </p>

    <FeedbackCard
      v-if="run" class="pt-8" product="Xfina Labs" tool="Funding Engine" repo="https://github.com/xfina-dev/xfina-labs"
      storage-key="xfina_labs_feedback_funding-engine" nudge="Found this useful? A minute of feedback shapes what we build next."
    />

    <Dialog v-model:open="sharing">
      <DialogContent class="sm:max-w-lg [&>*]:min-w-0">
        <DialogHeader>
          <DialogTitle>Share this comparison</DialogTitle>
          <DialogDescription>Anyone with the link can see everything in it: the price, <strong>your income range</strong>, and every way to pay <strong>with its name</strong>. The link itself holds the comparison; nothing is stored on a server.</DialogDescription>
        </DialogHeader>
        <CopyField :value="link" label="link" class="flex w-full [&>span:first-child]:flex-1 [&>span:first-child]:!block [&>span:first-child]:leading-9" />
      </DialogContent>
    </Dialog>
  </AppShell>
</template>
