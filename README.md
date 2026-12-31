# xfina-labs

Experimental finance tools at [labs.xfina.dev](https://labs.xfina.dev). Static, client-side only: user data stays in the browser.

| Tool | Path | Status |
|---|---|---|
| Funding Engine: pay upfront, or let the bank pay and pay it back, and which leaves you with more | `/funding-engine/` | new |
| Portfolio Engine: multi-asset portfolio backtesting (bring your own data) | `/portfolio-engine/` | design mock |
| Data guide: where to download each dataset and the file format | `/portfolio-engine/get-data/` | design mock |

## Stack and theme

Vue 3 + Tailwind 3, on [xfina-ui](https://github.com/xfina-dev/xfina-ui): the theme and every component every xfina.dev site shares, from npm and pinned to an exact version in `package.json`. The header, the family cards, the shadcn-vue components (buttons, cards, tables, selects, dialogs, badges, segmented controls) and every colour, light and dark, come from there; Labs defines none of its own. If a tool needs a component xfina-ui lacks, it is added to xfina-ui, for every site.

Labs keeps only its own composition: `src/components/AppShell.vue` (xfina-ui's header with the tool picker, the page, the family cards) and `PrivacyDialog.vue`, the consent dialog for its analytics, which the header's privacy button opens.

## Develop

```bash
npm install
npm run dev
```

## Funding Engine

The maths and the tax rates are [Xfingine](https://github.com/xfina-dev/xfingine)'s `funding` engine, loaded as its own WASM module (`xfingine/funding`); Labs keeps no copy of either. `src/funding-engine/` holds the rest:

- `comparison.js`: the comparison as plain data, its request to the engine, and its saved form. A setup that is unfinished or out of range is left out with the engine's reason. The price can fall due at once, in equal stages, or in the visitor's own. A loan's EMIs can start later, with the interest until then added to the loan or paid as pre-EMIs. Growth is a range, and interest rates follow the past or the visitor's own changes, the same for every floating loan. Every way to pay is run for each pair of their cases, all measured on the day the last loan of any case ends. A comparison is two scenarios: paying upfront, by any number of ways from cash flow or by selling investments, and letting the bank pay, by any number of card EMIs and loans. It has at least one of the first. Borrowing is set against the best upfront way, unless another is picked. `scenarios` gives the lead of each way to borrow by the last day: what the money not paid upfront earned, less what the bank took over paying upfront. The chart draws the money still kept (the engine's `growthByMonth` of the one less the other) against what is still owed (`owedByMonth`). Inflation changes how large a lead is, never whose it is. One Nominal | Real switch, as in Portfolio Engine, sets the unit of every result: as the money moves, or in the rupees of the payment date. It is pinned with the growth, repo rate and inflation cases in one bar while the results scroll. `leads` finds the growth rate at which borrowing starts to win, which is also its true cost a year: interest, GST, fees and any discount missed, as one rate.
- `BeforeBorrowing.vue`: advice shown with every result, the same whatever the figures: what to have in place first, and when not to borrow. The headline also says how borrowing ends up at the other growth rates, so a gain is never shown without its risk.
- `pastRates.js`: the low, average and high paths of the repo rate, one set for every floating loan, from the RBI's past policy rates on [Xfina Data](https://data.xfina.dev). A past period counts if it began within 1 point of today's rate, and is ranked by its first five years. A visitor can instead start from any month since April 2001 with three years after it (`StartPicker.vue`). Every path starts at the latest repo rate. Where the past runs out, the path is replayed backwards, so it never goes flat for good and never leaves the levels the rate has really been at. `SINCE` holds the RBI's decisions that the data file does not have yet: add each new one there, and remove it once the file has it. Also the lowest, average and highest yearly inflation over every stretch of 1 to 20 years since 2001, from the IMF's consumer prices there; it is taken out of future amounts and never changes the ranking. These two files are the page's only requests to another site, made when the page needs past figures it does not have, and they send nothing about the visitor's comparison. A comparison keeps its own copy of what it uses, so a link gives the same answer later.
- `share.js`: the whole comparison in a link's hash, compressed, as slidetake.com shares a deck. The hash never reaches a server. **Analytics must never read the page's address**, as a link carries the income range and setup names; a test checks this.
- `store.js`: the visitor's own comparison is saved in the browser. A shared link opens beside it and is saved only if they choose to keep it. Results are those of the last Run, and Share shares that run; a link opens already run. The last 50 runs are kept as inputs only, and worked out again when opened.

A change to what is saved needs a new `VERSION` in `comparison.js`: links of another version are refused with a clear message rather than half read.

`npm run test:js` runs the tests.

## Deploy

Cloudflare, as an assets-only Worker (same pattern as xsteer; all new xfina projects use Cloudflare, only sakthipriyan.com stays on GitHub Pages). One site, one deployment: tools are paths, not separate projects.

- Push to `main` → `.github/workflows/deploy.yml` builds and runs `wrangler deploy` → https://labs.xfina.dev
- `wrangler.jsonc` binds the custom domain; Cloudflare creates the DNS record.
- Repo secrets required: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`.
- Manual deploy: `npm run build && npx wrangler deploy`

### The data guide's tree

`src/portfolio-engine/tree.json` (asset class → region → vehicle → asset → the three oldest instruments) is generated. Regenerate it with `npm run build:tree`. It needs network and takes a couple of minutes. Where each date comes from:

- Indian funds and ETFs: the first NAV date on AMFI, via mfapi.in. This is the oldest history AMFI holds, which can be later than the fund's real launch.
- iShares ETFs: the inception date on the fund's own page.
- A few others (SPY, VOO, QQQ, VUAA, GLD, BIL, BNDW, EEM): a launch date typed into the script and flagged `manual`. Check these.

### Bookmarklets

Some sites (NSE Indices, NSE) only serve their data to a page on that site, so a page here cannot fetch it. For those the data guide offers a bookmarklet: a script the user drags to the bookmarks bar, clicks while on the site, and which saves the files to their disk. They then import the files in Portfolio Engine. It runs only on that site and sends nothing to Xfina.

**Terms of use.** A bookmarklet automates what a person can do by hand on a site, and site terms can restrict that. Before adding one for a site, read its terms and record the result here. A bookmarklet must stay user-initiated (one dataset per click, in the user's own browser and session), work within the site's own limits, never evade blocks or CAPTCHAs, and never send data to Xfina or host it. The guide card carries a short, plain note: it only saves the clicking, it is for the user's own study, Xfina never sees the data, Xfina is not affiliated with the site, and the site's terms apply as they do to a manual download (with a link).

| Site | Terms reviewed | Result |
|---|---|---|
| NSE Indices (niftyindices.com) | 2026-09-26 | Personal, non-commercial use only. Restricts "systematic or automated data collection" and copying or republishing content without written consent. Automation is therefore a terms question; the guide says so. Index Licensing and Data Subscription exist for commercial use. |
| NSE (nseindia.com), ETF price history | 2026-09-26 | Prohibits "systematic or automated data collection activities (including scraping, data mining, data extraction and data harvesting)", with no personal-use exception, and bars use of the data for "gaming, virtual trading or simulation" (aimed at gaming and virtual-trading products; backtesting is not clearly covered). Built anyway on the maintainer's decision that a browser macro doing the same clicks, one file at a time, in the user's own session, is not a service or scraper. The card says plainly what the terms say and leaves the choice to the reader. Re-check if NSE objects or the terms change. |
| Yahoo Finance | 2026-09-27 | Prohibits "any automated means, devices, programs, algorithms or methodologies... to access or collect data... for any purpose without our express, prior permission", with no personal-use exception. Yahoo also removed its CSV download button. Built anyway on the same reasoning as NSE's: a bookmark clicked by a person, one file at a time, that saves exactly the table the page renders, does the same thing as a person reading and copying it by hand; the card says so plainly. Used only for the handful of funds with no issuer, exchange or index NAV source (see below). |
| MCX (mcxindia.com) | 2026-09-27 | Prohibits "systematic or automated data collection activities... without MCX's written consent" and says content "shall not be copied or duplicated", with no personal-use exception; the same category as NSE's. Built anyway on the same reasoning as NSE's: a bookmark clicked by a person, one file at a time, that presses the page's own Show and Excel-export buttons, does the same thing as a person reading and downloading it by hand; the card says so plainly. |

Comparable open-source projects that do this against NSE for years include jugaad-data, nsepy, nsepython and NSEDownload; I found no takedown or legal notice against them, only IP blocking of heavy scrapers. That is not a guarantee. If Xfina Labs ever becomes commercial, revisit this.

One readable script per site in `src/portfolio-engine/bookmarklets/`, registered in `bookmarklets.js` by the website name the download list groups by. `bookmarklet.js` turns a script into the `javascript:` link (`__NAME__` tokens in the script are replaced with JSON when the link is built). They call the sites' own, undocumented data endpoints and page controls, so when a site changes, its one script is what to fix.

**A bookmarklet never reshapes data.** It gets the file the source itself provides: it drives the site's own form and presses the site's own download button, so the file is exactly what a manual download gives, named by the site. Xfina's importer reads each source's format, so there is no Xfina file format to maintain. Where a site caps how much one download returns, use the largest range it accepts and only fall back to several files (the importer merges pieces by date) when it will not. If a site has no download button but serves the data from an endpoint, save that raw response unmodified.

**A bookmark is made once and reused.** It has no dates or settings baked in (NSE Indices covers equity indexes from Total returns Index Values and debt indexes from Historical Index Data, whose files are the index level rather than a total-return series): it covers the supported indexes (or, for NSE, ETF symbols) selected in the download list (drag it again if the selection changes; its memory carries over). On the site it opens a small panel with three modes. *Update* (the default) fetches only what is new: it remembers, per index, the newest date that came back (in that site's browser storage) and starts the day after it, running to today, and an index it has never done gets its full history, so the first click brings in everything and later clicks bring in the difference. *Full history* redoes everything. *Custom* takes a start and end date. The panel shows the files it will download before Start. Any run, custom ones included, moves the memory forward to the newest date it saved, so after a custom 1 to 10 Sep the next Update starts on 11 Sep. The importer lets newer files replace older data for the same dates, so any overlap or repeat is harmless. The memory is per browser and per site address: clearing that site's data makes the next Update a full history. NSE serves both `niftyindices.com` and `www.niftyindices.com`, and browser storage is separate for each, so the bookmark always works on the `www` address (clicked on the other one it moves the page there and asks for another click). If the browser blocks storage the panel says so, and Update fetches the full history each time. The link is long (about 18 KB encoded), which the mainstream browsers accept.

**Pacing.** Like a person, the bookmark works the page's own form in view (each menu item and field is scrolled to and outlined in green as it is used). For each file it fills the form, waits, presses Submit, lets the results show, waits again, then saves the file. The two waits are halves of a random 6 to 9 seconds, and a countdown ring, always visible, shows them. Without folder access, after the third file the run also waits about 15 seconds (or until Continue now is pressed) so the browser's "allow multiple downloads" prompt can be answered. It has to run in the foreground tab: browsers pause background tabs, and NSE Indices' page does not load results in a hidden one, so parallel tabs do not work. In Chrome or Edge the panel asks for one folder and writes every file there; elsewhere the browser saves them by its own setting.

Currently: `nse-indices.js` (Nifty 50, Next 50, Midcap 150, Smallcap 250 Total Returns Index). NSE Indices' page refuses a range longer than a year (more than 365 days between the two dates), so a range of up to a year is one file and a longer one is split into one file per financial year (April to March), the ends partial. A whole financial year always fits, leap years included.

Scope: equity is index funds and index ETFs only; gold, liquid and gilt are included as well.

Adding a tool: create `<tool>/index.html` and `main.js` (mount a component inside `AppShell`), register it in `vite.config.js`, and add it to `TOOLS` in `AppShell.vue`.
