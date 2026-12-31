<script setup>
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from 'xfina-ui';

// What the sums cannot say: whether to borrow at all. The same for every run.
const LISTS = [
  { title: 'Have these first', items: ['An emergency fund of 6 to 12 months of expenses', 'Health, term and accident insurance', 'A stable income', 'All your EMIs well under 40% of your income'] },
  { title: 'Good reasons to borrow', items: ['A home', 'Education that raises what you can earn', 'A vehicle you need and can afford'] },
  { title: 'Do not borrow', items: ['To invest', 'For holidays, weddings or gadgets you could not pay for today', 'On a credit card you cannot clear, often at 30% to 48% a year', 'To keep up with others'] },
];
const SLIDES = 'https://sakthipriyan.com/building-wealth/slides/why-debt-is-a-tool-not-an-enemy/';
</script>

<template>
  <Card class="bg-card border-border shadow-sm">
    <CardHeader class="pb-4">
      <CardTitle class="text-xl">Before you borrow</CardTitle>
      <CardDescription>Debt is a tool, not an enemy. These matter more than a small gain.</CardDescription>
    </CardHeader>
    <CardContent class="space-y-5">
      <div class="grid gap-5 text-sm sm:grid-cols-3">
        <div v-for="l in LISTS" :key="l.title" class="space-y-2">
          <h4 class="font-semibold">{{ l.title }}</h4>
          <ul class="list-disc space-y-1 pl-4 marker:text-muted-foreground"><li v-for="x in l.items" :key="x">{{ x }}</li></ul>
        </div>
      </div>
      <p class="text-sm">Paying upfront for peace of mind is a fine choice too. Know the numbers, then decide.</p>
      <p class="text-xs text-muted-foreground">More in the slides: <a :href="SLIDES" target="_blank" rel="noopener" class="underline underline-offset-2 hover:text-foreground">Why Debt Is a Tool, Not an Enemy</a>.</p>
    </CardContent>
  </Card>
</template>
