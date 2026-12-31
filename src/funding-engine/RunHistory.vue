<script setup>
import { ref } from 'vue';
import { PencilLine, Trash2 } from 'lucide-vue-next';
import { Button, Card, CardContent, CardDescription, CardHeader, CardTitle, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from 'xfina-ui';
import { borrows, fromJson, rupees } from './comparison.js';
import { MAX_HISTORY, clearRuns, editRun, openRun, removeRun, rules, run, runs, unit } from './store.js';

const aheadBy = (e) => (e.choice === undefined ? undefined : unit.value === 'Real' ? e.ahead : e.nominal);
const clearing = ref(false); // asked once, in place
const when = (at) => new Date(at).toLocaleString('en-IN', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const about = (entry) => {
  const { price, setups, growth: { min, max } } = fromJson(entry.text), n = setups.filter(borrows).length, u = setups.length - n;
  return { price: rupees(price), ways: `${u > 1 ? `${u} upfront, ` : ''}${n} ${n === 1 ? 'way' : 'ways'} to borrow`, growth: `${min === max ? min : `${min}% to ${max}`}% growth` };
};
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="flex flex-row flex-wrap items-start justify-between gap-4 space-y-0 pb-4">
      <div class="space-y-1.5">
        <CardTitle class="text-xl">History</CardTitle>
        <CardDescription>Your last {{ MAX_HISTORY }} runs, kept in this browser. Each run is measured when its own longest loan ends, so put EMIs and loans in one run to compare them.</CardDescription>
      </div>
      <div v-if="runs.length" class="flex shrink-0 items-center gap-2">
        <template v-if="clearing">
          <span class="text-sm">Clear all {{ runs.length }}?</span>
          <Button size="sm" variant="destructive" @click="clearRuns(); clearing = false">Clear</Button>
          <Button size="sm" variant="outline" @click="clearing = false">Keep</Button>
        </template>
        <Button v-else size="sm" variant="outline" @click="clearing = true">Clear all</Button>
      </div>
    </CardHeader>
    <CardContent>
      <p v-if="!runs.length" class="text-sm text-muted-foreground">No runs yet.</p>
      <Table v-else class="min-w-[46rem] [&_td]:px-2 [&_td]:py-2.5 [&_th]:px-2">
        <TableHeader>
          <TableRow class="hover:bg-transparent">
            <TableHead>Run</TableHead><TableHead class="text-right">Price</TableHead><TableHead>Compared</TableHead><TableHead>Better choice</TableHead>
            <TableHead class="text-right" title="In the middle case, over the other scenario">Ahead by</TableHead><TableHead><span class="sr-only">Actions</span></TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="e in runs" :key="e.id" class="cursor-pointer" :class="run?.id === e.id && 'bg-primary/5'" @click="openRun(e)">
            <TableCell class="whitespace-nowrap"><button type="button" class="text-left hover:underline" title="Open this result">{{ when(e.at) }}</button><span v-if="e.taxYear !== rules.taxYear" class="block text-xs text-status-warning-text" :title="`Opening it works it out again with ${rules.taxYear} rates`">{{ e.taxYear }} tax rates</span></TableCell>
            <TableCell class="whitespace-nowrap text-right tabular-nums">{{ about(e).price }}</TableCell>
            <TableCell>{{ about(e).ways }}<span class="block text-xs text-muted-foreground">{{ about(e).growth }}</span></TableCell>
            <TableCell>{{ e.choice ?? '–' }}<span v-if="e.choice && e.cases > 1" class="block text-xs text-muted-foreground">in {{ e.choiceIn }} of {{ e.cases }} cases</span></TableCell>
            <TableCell class="whitespace-nowrap text-right tabular-nums" :title="aheadBy(e) === undefined ? 'Open this run to work it out' : undefined">{{ aheadBy(e) == null ? '–' : rupees(aheadBy(e)) }}<span v-if="aheadBy(e) != null" class="block text-xs text-muted-foreground">by {{ e.by }}</span></TableCell>
            <TableCell class="whitespace-nowrap text-right">
              <Button variant="ghost" size="icon" class="h-8 w-8 text-muted-foreground" aria-label="Load into the steps" title="Load into the steps, to change and run again" @click.stop="editRun(e)"><PencilLine class="h-4 w-4" /></Button>
              <Button variant="ghost" size="icon" class="h-8 w-8 text-muted-foreground" aria-label="Delete this run" title="Delete" @click.stop="removeRun(e)"><Trash2 class="h-4 w-4" /></Button>
            </TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </CardContent>
  </Card>
</template>
