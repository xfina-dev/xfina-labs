# Changelog

All notable changes to Xfina Labs. The site deploys from `main`, so a change is
live as soon as it lands; the dates below are when it did.

## Unreleased

### Fixed

- A perpetual rebalance now carries its step-down window in its name, as `10% → 5% over 12m`.
  Two perpetual runs differing only in that window behave differently but were showing the same
  name, so a comparison of them could not say which row was which.

### Fixed

- A gain taxed at slab rates is now charged what it adds to the year's income tax, instead of
  the gain multiplied by the marginal rate at the salary. Those agree only for a gain too small
  to move the taxpayer up the table, and they diverge catastrophically where the salary sits
  inside a surcharge relief band: there an extra rupee really does cost about a rupee, because
  relief is clawing the surcharge back, and that rate was being applied to the whole gain. A
  plan whose salary reached 1,00,91,250 in its final year paid **100.00%** of a 2.7 crore debt
  gain, against 12.47% for the same plan held in Indian equity. It now pays 40.45%, which is
  what the bands it spans actually come to. Every debt-containing figure the engine has ever
  produced for such a plan was overstated.

### Added

- `--fx FILE` and `--cpi FILE` on the CLI's `run` and `sweep`. A request carries its USD/INR
  and price-index series as inline date-value pairs because the page fetches them from Xfina
  Data, and there is nothing to fetch from a terminal. Without them no asset quoted in dollars
  could run from the CLI at all, which was most of the catalogue.
- `parse_points` in `engine/src/files.rs`, reading a reference series as Xfina Data publishes
  it. This was the page's `parsePoints`, and the CLI needed the same reading.

### Fixed

- `run --data DIR request.json` read the directory as the request file. The old reading took
  the first argument that did not begin with `--`, and a flag's value does not either.

### Added

- Run says so when the plan invests nothing, instead of running and handing back a table of
  zeros. A zero lumpsum with a zero savings rate is a plan that can only answer zero, and a
  screen full of zeros reads as a broken engine rather than an empty portfolio. Whether a plan
  contributes is the engine's answer, not a guess at the input fields.

### Changed

- One implementation of every number. The page carried its own copy of the salary curves, the
  income-tax slabs and the tax-class rules, so that the Plan step could draw without waiting
  for a megabyte of WebAssembly. That copy is gone. `plan.js` and `tax.js` hold no arithmetic
  at all now; they forward to `engine/src/portfolio/`, and between them they went from 199
  lines to 78.
- The engine is loaded before the page mounts rather than on first use. Everything it exports
  is an ordinary synchronous call once loading has finished, so waiting for it once in
  `portfolio-engine/main.js` left every call site unchanged.
- The classification rules moved into `tax.rs` beside the table of rates they feed, where they
  belonged: the rules and the rates could previously disagree, in different languages.
- The drift chart takes its total from the engine's own per-month figure instead of working
  out the same half-sum again. Two statements of one definition is how a chart and the number
  printed above it come to disagree.
- Why this was worth doing, rather than keeping a fixture to hold the two copies together:
  that fixture could only ever prove the two agreed, and they were wrong together. Income tax
  had no marginal relief at the surcharge thresholds in either language, so a hundred rupees
  of extra salary could cost five lakh in tax.

### Removed

- `tests/tax.test.mjs`, which tested the removed implementation. Its one check that was not a
  duplicate, the walk over every instrument in the catalogue, is now in `engine/tests/`.
- `contributionAt` from `plan.js`: nothing had called it.

### Added

- Sweeps: many mixes over one history, from the CLI. `npm run cli sweep <request.json>
  --step 10` generates every allocation over the request's assets in ten-percent steps and
  runs each one under each strategy, writing the comparison as CSV. Two assets in tens is
  11 runs, three is 66, four is 286. A fourteen-year two-asset sweep of 22 runs takes under
  half a second.
- `engine/src/portfolio/scenarios.rs` implements `compute_scenarios` to the shape specified
  for `xfingine::portfolio::compute_scenarios` (xfina-dev/xfingine#14), down to the field
  names, so that when that lands this module is deleted rather than rewritten. A scenario
  inherits whatever it leaves out; a partial allocation keeps the base weight for assets it
  does not name; naming an asset the portfolio does not hold is an error rather than a
  silent no-op, because a typo in a sweep would otherwise read as a finding.
- A scenario cannot vary the market data, and that is enforced by the type rather than by a
  check: `Scenario` has no field for files, period or currency. Every run in a sweep sees
  the same prices over the same period, which is what makes a difference between two rows a
  difference between two decisions and nothing else.

### Removed

- `PlanRequest.taxRate`, dead since income tax became the current year's slabs. Nothing had
  read it; serde ignores unknown fields, so a request saved while it existed still runs.

- The engine from a terminal: `npm run cli`. `verify <dir>` reads every file in a directory
  and says what each one turned out to be, which until now could only be had by importing
  files into a browser one at a time. `run <request.json>` runs a backtest and prints the
  figures, or the whole result as JSON with `--json`. On the real downloads that is 379 files
  read in one command, and a fourteen-year two-asset backtest without opening a page.
- It is the same engine, not a second one. Reading a file was buried inside the `readFile`
  WebAssembly binding, so the only way to find out how a publisher's download is read was to
  open a browser. That work is now `engine/src/files.rs::read_series`, which knows nothing of
  WebAssembly, and the binding is a shim over it that adds only the session store and the
  handle. The browser and the CLI read a file by calling one function and run a backtest by
  calling one function, so a figure that differs between them is a bug, not a difference of
  approach.
- The CLI is behind a `cli` Cargo feature and `wasm-pack` builds only the library, so none of
  it reaches the 1.2 MB module the page loads.

- Drift as a figure, not only a chart. Two numbers now sit with the rebalancing results: the
  drift the portfolio typically carried, and the worst single month of it. A month's drift is
  half the sum of the distances from the target weights -- the share of the portfolio sitting
  in the wrong asset -- which is the measure the perpetual strategy's own limits are already
  written in, so the figure and the dial that controls it speak the same units.
- The typical figure is weighted by what the portfolio was worth, not by months. A fifty-year
  run built from monthly contributions holds a few percent of its final value for the first
  twenty, and counting those months equally would score a strategy on the stretch where almost
  nothing was at stake. The worst month is reported in full, because an average hides the
  shape: drift that climbs steadily and drift corrected every year can average the same.
- They sit above what was paid to control them -- the tax on rebalancing, the turnover, the
  trades -- on purpose. Drift measures how faithfully a strategy held the plan, not how safe
  it was, and it is bought with taxable sales. Shown alone it would invite minimising it, which
  is not the goal; shown over its costs it reads as one side of a trade. Volatility and max
  drawdown remain the figures for how much the portfolio actually moved.

- Tax follows the current year's rules, and the holding, instead of two flat rates.
  Income tax was a flat 20% of salary somebody had typed; it is the slabs now, on each
  year's salary, with the standard deduction, the 87A rebate and its marginal relief, the
  surcharge and cess. A salary that grows through a run climbs the bands as it goes, which
  a flat rate could not show: on the default plan the first year's monthly investment moves
  from ₹30,000 to ₹35,063, because ₹15 lakh never did pay 20%.
- Capital gains follow what the holding is: three rates over the catalogue's 121 datasets.
  Indian equity (40) is long after twelve months at 12.5%, with the first ₹1.25 lakh of each
  year's gains exempt and 20% short. Indian debt (20) is never long-term, so every gain is
  ordinary income at the slab rate. Everything else (55) takes twenty-four months, pays 12.5%
  long and the slab rate short, and gets no exemption -- that is every US and Global holding
  whatever it holds including gold, and an Indian gold fund of funds. Region is read before class, so a US
  treasury ETF is taxed as a foreign holding and not as Indian debt, and an Indian feeder fund
  investing in the Nasdaq is not an equity-oriented fund.
- Gold is three answers, not one, and the wrapper decides which. An Indian gold ETF is listed
  here, so it turns long-term in twelve months -- but it is not equity, so it gets neither the
  exemption nor equity's 20%, and a short gain is ordinary income (4 datasets, the MCX spot
  index among them). Gold held abroad is not that: a US, Swiss or Canadian gold ETF is a
  foreign security first and gold second, so it takes twenty-four months like everything else
  held abroad. And an Irish gold ETP is an ETC, a debt security rather than a fund however much
  metal stands behind it, so it is taxed as debt and never turns long-term at all (2 datasets).
  A listing now travels with a matched instrument, which is what makes that last one possible.
- Losses count. A lot sold below cost used to be ignored, so a strategy that sold into a
  fall was taxed as though the fall never happened. A loss is carried now and set against a
  later gain, short-term against either kind and long-term only against long-term.
- These apply one year's law to every year a run covers, deliberately: the question is what
  a plan would have produced under the rules you face today. `tax.rs` names the year, and
  `tests/data/income-tax.json` holds what each salary pays, read by both the engine's tests
  and the page's, because the page works out the contributions itself and the two must not
  drift.

- `tidy-data.py` no longer reports a file as retired without moving it. Two
  copies wholly inside a third can carry the same name -- the same download taken
  twice, one of them into a run folder -- and only the first could take that name
  in `superseded/contained/`; the rest went nowhere, having already been printed
  as retired and counted out of `sources.json`, so the folder kept a file the run
  said it had dealt with. They go under the folder they came from now, and a copy
  that still cannot move says so. A browser's " (1)" suffix is also read past
  when matching: it sits between the publisher's name and the extension, where it
  stopped the range being read at all, and a file with no range is never compared
  against any other.

- Download addresses that must end at today are filled in when the page loads,
  instead of carrying whatever date `build-tree.mjs` last ran on. Nasdaq's index
  export held `endDate=2026-09-28` from late September until 12 December, so every
  NDX and XNDX download taken in those ten weeks stopped on 28 September, which
  from the outside was indistinguishable from Nasdaq having stopped publishing --
  three downloads on three different days returned the same 6,938 rows. WSJ's three
  addresses had frozen the same way at 2 October, and Yahoo's two at the same date.
  The generator now writes a token (`{today}`, `{todayMdy}`, `{todayEnd}`, and
  `{daysSince:<date>}` for the row count WSJ wants alongside its range) and
  `freshen.js` fills it in, so an address cannot go stale between runs of a script.
  Nasdaq is also now one of the publishers `refresh-direct.py` fetches, since its
  export is a single address: NDX and XNDX no longer need a download by hand.

- Two scripts for the folder downloads are kept in, `scripts/tidy-data.py` and
  `scripts/refresh-direct.py`. The bookmarklets ask for one folder per run, so a
  run's files land flat in a folder named for the day, while the folder's own
  README asks for one folder per publisher; the first puts them back that way and
  can be run after every download, since it only moves files -- never deletes or
  renames one, and a second run on a tidy folder moves nothing. It also writes
  `sources.json`: what is held per dataset, the range it covers, and where it is
  short, which is how a gap between files becomes visible at all.
- Of the eleven publishers the Download stage offers, two serve their file at one
  address, and `refresh-direct.py` fetches those without a browser. It reads the
  addresses from `tree.json`, beside the fund each belongs to, rather than keeping
  a second list to drift, and checks every answer before writing it: a publisher
  behind a bot check answers with an HTML page and HTTP 200, which must never be
  filed as a price history. iShares' own `.xls` is SpreadsheetML, so XML is
  accepted and only HTML is turned away.

- A series can be deleted from the Manage stage, every file of it at once: a
  Nifty 50 history is fifty-five files and an overnight rate index seventeen,
  and there was only one file at a time or everything at once before. It asks
  first, in the row it would empty and naming how many files go, and removes
  them in one pass rather than one transaction per file.
- **Use** takes a series to the Portfolio Engine with that series already picked
  for its asset, rather than only landing on the page -- the Assets step reads
  the same stored picks this writes.

- A held series opens in Manage: chart, calendar and table, level or change,
  a period by preset or by date, with the change and the CAGR over it. It is
  xfina-ui's `SeriesExplorer`, given a loader rather than rows, so the only
  series ever parsed is the one somebody opens -- the table itself still draws
  from stored metadata without the WebAssembly module. What it shows is what a
  run reads: `seriesCsv` in the engine stitches a series' files the way a
  backtest does, preferring the publisher's adjusted twin and reducing a polled
  day to its last reading, so the chart and the backtest cannot disagree.

- Import takes a whole folder, not just files. Data downloaded per publisher is
  already one folder each, so a publisher's year of downloads is one action
  rather than ninety-seven. Notes, archives and whatever the OS leaves behind --
  a `README.md`, a `.DS_Store` -- are passed over quietly and counted as
  skipped, not reported as failures, and a file that cannot be read is named
  without stopping the rest. What a folder came to is one line: "2 files read
  and kept in this browser. 2 skipped. 1 could not be read".

- **The Portfolio Engine runs on real data.** A new Rust crate, `engine/`, built
  to WebAssembly, composes [`xfina`](https://github.com/xfina-dev/xfina) (which
  reads each publisher's download into a price series) and
  [`xfingine`](https://github.com/xfina-dev/xfingine) (the computation). The
  design mock's `mockData.js` and `resultsData.js` are gone: every figure in the
  results, and in the CSV, JSON and PNG exports, now comes from the files the
  user imported. Run history and comparison carry the engine's own results.
- **Imports are kept in this browser.** Files survive a reload: their metadata
  and their raw bytes are stored in IndexedDB (`vault.js`), in two stores. A
  reload draws the import table and the run history from the metadata alone,
  without loading the WebAssembly module at all; the bytes go into the module
  only when a run needs a series it does not hold. The four steps' settings --
  which series each asset uses, the weights, the plan and the rebalancing rules
  -- are kept alongside them, so a reload comes back to the same setup.
  Select Assets says how much is stored and lets it all be deleted; deleting a
  file deletes its bytes with it. Nothing is uploaded, and nothing leaves the
  browser.
- **Checks that a backtest actually needs.** A file whose values jump by a round
  multiple with no split recorded against it -- a fund that splits its units ten
  for one, which AMFI's export does not mark -- is rejected with the date and
  the ratio, rather than silently producing a 90% fall. Any other move beyond a
  quarter in a day is flagged for a second look, as is a date a file gives more
  than one value for. A publisher that polls, such as MCX, is not caught by the
  last of these: several readings a day is what its series is.

### Changed

- A series with something to check is no longer offered in the Assets step at
  all. That step picks among series that are ready; what to make of a check
  belongs with the notes themselves, on the Series screen, so the row that
  offered to show them is gone. Such a series is still usable: **Use** on the
  Series screen picks it for its asset, and a series picked that way is listed
  in the step, badged `Check`, as the series the run reads.
- The Assets table's header and its asset-class highlight reach the right edge
  again. Its `colgroup` still declared the column the file count used to sit in,
  and a fixed-layout table reserves a column nothing fills.

- Manage's tables say where a series came from. With the same instrument
  available from several publishers, that is the column that settles which one
  you are looking at, and it shows in both tables since their rows match.
- `View` and `Close` are one width, so the column no longer resizes and the rows
  no longer shift under the pointer when a series opens. The same was true of
  `View`/`Viewing` in the run history, and is fixed there too.

- The series that come with the Portfolio Engine have a box of their own on
  Manage, beside what you hold rather than inside it: they are published by
  Xfina Data and fetched, not files anybody imported, and the provenance is the
  point. Their rows behave like any other now -- **View** opens the chart in the
  row beneath, with the calendar and the table. The rate sheet draws both of its
  columns, TT buy and TT sell, and the CPI series draw monthly. Where one cannot
  be fetched, the row says so instead of showing an empty chart. Which of each
  pair a run uses is still picked with the run, in the Assets step.

- The Series screen reads as a page rather than a bar: its own header with what
  it is for and the way back to the Portfolio Engine; the note on where
  downloaded data goes lifted above the stages, since it is true of the whole
  screen and not of choosing; and the stages themselves drawn as a path, left to
  right in the order the work goes, the one you are on filled and a count only
  where something is outstanding.
- What you hold is grouped by region and asset, the way the Assets step groups
  the same catalogue -- one grouping, in `catalogue.js`, read by both, rather
  than two shapes for the same information. A series opens with **View** and the
  chart is drawn directly under the row it belongs to; the per-row `Use` link is
  gone, now that the header carries the way back.

- The Series screen is four stages -- Selection, Download, Import, Manage -- one
  rendered at a time, with a bar across the top that is both where you are and
  what each stage has left to do: `Selection 12 chosen · Download 9 to get`. The
  four used to stack into a single scroll that held a wizard, a list of site
  cards, a drop area and a table, all wanting different densities. The bar is
  always clickable, because a wizard you cannot leave is worse than a long
  scroll. Arriving, the stage with outstanding work opens -- nothing chosen
  opens Selection, something chosen but not held opens Download, files that
  matched nothing open Import, otherwise Manage -- since downloading happens
  outside the browser and you nearly always come back mid-pipeline. Download
  hands over to Import explicitly rather than pretending the app can tell a
  download happened.

- Two things were called Series. The screen is now **Series**, at
  `/portfolio-engine/series/`, named for what it holds; the Portfolio Engine's
  first step is **Assets**, named for what it does -- it picks which series each
  asset uses. `/portfolio-engine/datasets/` redirects to the new URL and carries
  its hash across, as `/get-data/` already did.

- The engine's first step sheds the last of its file management: the file-detail
  dialog is gone, and with it the series name as a button -- the files behind a
  series, and their checks, belong on the screen that manages them. The footer
  line pointing at that screen goes too; what is left in its place is the one
  thing this step could not otherwise say, a warning when imported files matched
  no asset and so appear in none of its rows.
- An asset whose picked series reaches as far back as any of that asset's
  datasets is ticked beside its `max N years`. Unticked is the signal worth
  having: the pick, or what has been imported for it, starts later than it could.

- The Series step offers only series whose files came back clean. One with a
  note against it -- a gap, a cross-check that did not reconcile, a move worth a
  second look -- is held back behind "N more with something to check", is never
  picked automatically, and carries a `Check` badge once brought out. Including
  one is then the user's own decision, taken after reading what the note says. A
  warned series that is picked stays listed whatever happens, so a run can never
  read a series the table does not show.

- The Series step's table drops its Files column, and `Since` becomes `Range`,
  reading `1999-06-30 → 2026-11-09` on one line instead of a start with the end
  beneath it. The files behind a series, and their checks, open from the series
  name now that no column carries the count: file management is Datasets' job,
  and this step is for picking what a run reads.

- The way to Datasets is a **Manage** button in the Series step itself, above
  the step's cards and right aligned: the same width, height and colour as Run
  below it, from one shared definition, so the two things the page asks of you
  -- set the series, then run them -- are offered the same way. It replaces the
  row of text and a Datasets button that sat above step 1.

- An asset is identified by its region and its name together -- `in:Gold`,
  `us:Short duration` -- rather than by its name. Three of the catalogue's
  assets share a name across regions, so a name was never an identity, and
  identity was being taken from a label that exists to be read. One helper
  (`identity.js`) produces it and every map, `:key`, band override, drift series
  and CSV heading goes through it; the page still shows `Gold`, with the region
  tab and the chart colour giving the context. Nothing stored changes format, so
  files and run history already in a browser read back unchanged, and a run
  saved before assets carried an id falls back to its name and charts as it did.

### Fixed

- Marginal relief at the surcharge thresholds, in `engine/src/portfolio/tax.rs` and its twin
  `src/portfolio-engine/tax.js`. The surcharge was applied without it, so a hundred rupees of
  extra salary at the fifty-lakh line cost 1,12,354 in tax, at the one-crore line 1,34,196 and
  at the two-crore line 5,80,359. The tax a plan paid therefore fell and rose with the salary
  rather than only rising, and a backtest whose salary climbed through a threshold showed a
  rise in pay leaving the investor worse off. The Act caps tax plus surcharge at what was
  payable at the threshold itself plus every rupee earned above it, which is what both files
  now do. No figure outside a relief band moves.
- The section 112A exemption is the taxpayer's year, not the holding's. The ledger reset the
  year's 1.25 lakh to whatever the sale that happened to open the financial year was entitled
  to, so a run that sold debt in April -- where the allowance is nil -- lost the allowance for
  every equity gain it realised in the eleven months after. The same two sales in the other
  order paid 15,625 less on identical prices.
- Tax no longer depends on the order the assets were listed in. The carried losses and the
  exemption are each consumed by whichever gain reaches them first, and gains were charged
  asset by asset in request order: reversing the assets of one run turned 1,26,228 of exit tax
  into nothing, because the loss on a falling holding arrived after the gains it should have
  sheltered. A month's sales and the notional sale at the end are each one instant, so both are
  now charged losses first, then gains dearest rate first, and within a rate the gains with no
  claim on the exemption before those with one.
- A portfolio sitting exactly on its targets no longer reports trades it did not make. An
  overweight is the difference of two nearly-equal numbers the size of the whole portfolio, so
  on target it comes out as an ulp of that value rather than zero -- and every strategy tested
  it against zero. A ten-crore-a-month plan over prices that never moved reported two calendar
  rebalances and sold four ten-millionths of a rupee: nothing in money, but two phantom rows in
  the transactions table, two months in the rebalance list and a trade count of 2 where the
  answer is 0.

### Changed

- `tests/data/income-tax.json` is derived by hand instead of being generated. It held whatever
  `income_tax()` produced, written by running the code the file was supposed to check, which
  proved only that the engine and the page agreed with each other -- both could have been
  wrong together, and at the surcharge thresholds they were. Every row is now worked out from
  the Act with the arithmetic beside it, so a figure can be checked with a pencil, and the test
  reads the file instead of writing it. Nine rows were added at the edges an off-by-one hides:
  the rebate limit and a rupee past it, and each surcharge threshold exactly, a hundred rupees
  past, inside the relief band and past where relief stops biting.
- Invariants over generated runs, in `engine/tests/invariants.rs`: a few thousand runs across
  asset counts, allocations, strategies and price paths -- including a series that only falls,
  one that never moves and one that doubles and halves back -- checking what must hold for all
  of them. The weights add up, the value is the units times the price rebuilt from the
  transactions alone, no unit appears or vanishes, drift stays in [0, 1], no year gives away
  more exemption than it has, no sale is taxed more than its gain, a strategy that made no
  trades paid no tax, and the order of the assets changes nothing. The last of those is what
  found two of the fixes above.
- The metrics against closed forms, in `engine/tests/closed_forms.rs`: a series compounding at
  a constant 10% a year gives a CAGR of exactly 10% whatever the contribution plan; a flat
  series earns, risks and owes nothing; a single lumpsum has one cash flow, so its XIRR and its
  CAGR are the same number; volatility is the standard deviation worked out by hand, which pins
  the `n - 1` divisor and the annualisation by root twelve. These catch the sign errors and
  annualisation mistakes that a recorded figure never will.
- Assertions that could state an exact figure now do, rather than checking a direction. The
  drift a buy-and-hold run ends at is recomputed from the contributions and the prices; the
  volatility of a known path is its standard deviation; real returns are asserted as the
  nominal ones deflated rather than merely smaller; and the tax at each edge of the slabs is
  the figure, not an inequality.

- `scripts/tidy-data.py` reads the range out of an MSCI filename, which it did
  not before: MSCI's downloads were counted as stating no range at all, so a
  month-old copy of an index sat beside the current one with nothing to say it
  was spent. The frequency is part of the instrument here, because MSCI serves
  daily figures only for the last four years -- a three-year daily file is not an
  older copy of the full monthly one and must not be read as sitting inside it.

- NSE has moved from `nseindia.com` to `nseindia.in`, and the old address now
  answers 301 to the new one. That broke the ETF bookmark outright rather than
  merely sending it the long way round: the panel compares the page's hostname
  with the one it expects and, on a mismatch, navigates to the address it holds --
  so it sent the browser to `.com`, which redirected back to `.in`, which the
  panel again found wrong. Pressing the bookmark just bounced.
  Every address Xfina Labs holds for NSE is now the `.in` one, `scripts/build-tree.mjs`
  included, so a regenerated tree keeps the fix. The page itself is unchanged --
  each field the bookmark fills in is still there under the same id. niftyindices.com
  and amfiindia.com have not moved.

- The stored download address for the iShares Gold ETF (CH) answers with a page
  rather than the fund's file. It was the only one of the twenty-one still in
  iShares' older `.ajax?fileType=xls` form, which that site no longer serves; the
  address on the fund's own page is the same `get-fund-document` form every other
  fund uses, with Switzerland's own site and locale. Read off the page rather than
  guessed, since a wrong address here answers HTTP 200 with HTML.

- An Update of a bookmarklet's data no longer leaves the current financial year
  in slivers. It asked for the day after the last one it had, so updating on a
  Friday wrote a five-day file, and a month of updating left a dozen of them
  beside each other -- worst on NSE Indices, whose page takes only one year per
  request, so a financial year was already its own file. An Update now starts at
  1 April of the year the new data falls in: the same one request per dataset,
  and one whole file per financial year, each run's superseding the last.
  Whether a dataset is up to date is still judged on the day after the last one,
  so nothing that was up to date now looks stale, and Full history is unchanged.

- A series' View, Use and delete controls sit on one line. The column they share
  is narrower than the three of them, so each had wrapped onto a line of its
  own.

- The Portfolio Engine page would not load at all when any saved run had no
  drawdown episode. A cash-like series -- an overnight rate index, a liquid fund
  -- never falls below its peak, so there is no trough to name, and the note
  under Max drawdown read the first episode of an empty list. It threw inside a
  computed the whole page is built from, so one such result among the saved runs
  took down the page rather than one figure. It now reads "never fell below its
  start", and the drawdown table says so too instead of showing an empty body.

- A band of its own, set on one asset under Threshold rebalancing, was applied
  to the wrong asset -- and only when exactly one asset had one. The engine took
  a band by its position in the map it arrived in, so a second own band made
  both assets fall back to the shared band, and a single one was applied to
  whichever asset sorted first. Bands are now looked up by the asset's id, so
  one belongs to the asset it was set on, several work together, and one left
  over from an asset that is no longer picked is dropped instead of appearing to
  do something.

### Changed

- Select Assets no longer offers `Get` for a dataset whose site only serves its
  data to a page on that site: those come down with the bookmark in How to get
  data, so a link to a download section led nowhere. The `To download` badge and
  the row stay, as the pick is still outstanding. The Download icon on a region's
  tab now counts only what is left to fetch by hand, so it does not advertise a
  download with nothing to click, and the footer line says "to bring down with
  their bookmarks and import" when every outstanding pick comes that way. Which
  sources those are is derived from the bookmarklets themselves
  (`hasBookmarklet` in `bookmarklets.js`), not listed, so it stays right as
  bookmarklets are added or removed: today AMFI, NSE, NSE Indices, MCX, Tiingo
  and WSJ.

### Changed

- What was chosen in Choose is kept beside the files, in this browser's own
  store, instead of in `localStorage`. The picks and the files used to live in
  two stores with no key in common, which is why the app reconciled them by
  comparing names as it drew; the names went when a file started recording its
  catalogue instrument, and this puts the two halves in one place. The old key
  is read once and then left exactly where it is, so an earlier version of the
  app still finds its picks, and a pick naming a dataset the catalogue no longer
  has is dropped quietly rather than showing a row for something that is not
  there. The database upgrade only adds a store: imported files and run history
  are untouched by it, and a failure part way leaves the picks unmigrated rather
  than losing anything.
- The Portfolio Engine's first step is **Series**, and only picks what a run
  reads: one loaded series per asset, the reference series this run converts
  with and deflates by, and the period they make. Importing, downloading, what
  was read but matched nothing, and the storage this browser is using have all
  moved to Datasets, with a line and a link where something is missing.
- Which USD/INR and which CPI series a run uses stays with the run. Those are a
  choice between the one to prefer and one with a longer history, and it changes
  what a run reports -- the FX pick rescales every dollar asset, the CPI pick
  drives every Real figure -- so it belongs where the run is set up, beside the
  per-asset pick. What Datasets owns is the provision: that they exist, who
  publishes them, what each covers and why the long-history one is there.
- Where a run starts before the preferred reference series covers, the pick says
  so: "Your run starts 2005-04-01, before SBI forex card covers (2020-01-06).
  BIS USD/INR goes back further." Nothing switches on its own.

### Added

- Choose and Get are on Datasets now, so the whole job is one screen: the
  wizard, every asset for the path it leads to, the per-site download steps, the
  bookmarklets and each publisher's terms, all moved whole -- the notes about a
  publisher's limits (NSE one financial year per request, AMFI five years at a
  time) are what this tool knows, and none of it changed in the move. The old
  `/portfolio-engine/get-data/` URL redirects to the new screen and carries the
  wizard's path with it, so a bookmark still lands where it meant to.
- Where a file cannot say which instrument it is, Datasets asks once and
  remembers. AMFI's NAV export names a scheme without its plan, so a file of the
  ICICI gilt fund covering only recent months could be the Regular plan or the
  Direct one; the dates settle it where the plans began at different times, and
  where they do not the row offers the candidates and keeps the answer against
  the file. One answer covers every file of that series, including ones imported
  later, and it survives the file being re-read. An unresolved file is still
  usable in a run -- the asset is certain even when the instrument is not -- and
  it is only the Datasets row that waits. Where the files argue with the answer,
  starting before the plan that was chosen existed, the row says so.
- **Datasets**, a screen of its own at `/portfolio-engine/datasets/`, where
  getting data happens end to end: choose what you want, download it from the
  publisher, import the files, and see what this browser holds. Import and Hold
  are there now -- a drop area, and one row per dataset with the catalogue
  instrument it resolved to, what it covers, its files and its checks, plus
  anything read but unmatched and the storage this browser is using. Choose and
  Get still live in How to get data and move across next. The screen draws
  entirely from the stored metadata, so opening it fetches no WebAssembly.

### Changed

- An imported file records what it is when it arrives -- which asset it belongs
  to and, where the file says so, which catalogue instrument -- instead of the
  page working that out by comparing names each time it drew. The picks made in
  How to get data and the files in this browser had no shared key, so the two
  were reconciled by name at display time, and that one decision is behind most
  of the recent crop of bugs: the scheme name whose plan sits in the middle, the
  `To download` badge that would not clear, the Regular-versus-Direct ambiguity.
  The comparison is gone rather than ported. A stored match is re-made only when
  the file is read by a newer parser or the catalogue changes, neither of which
  happens while a screen is being drawn.

### Fixed

- An index published under a name the catalogue does not use went unmatched.
  NSE calls its overnight-rate index `NIFTY 1D RATE INDEX`, which is what a
  download says; the catalogue lists it descriptively as `NSE short-duration
  debt index (Liquid or 1D Rate)`. The two share no identifying word, so every
  pass failed and seventeen files of good history filed under nothing. An
  instrument now carries `aliases` -- the other names it is published under --
  written by `scripts/build-tree.mjs` and matched by exactly the same rules as
  the catalogue's own name, so the next publisher whose naming differs is a line
  of data rather than a change to the matcher. Three entries have them: the two
  NSE debt indexes (the G-Sec one matched only because its name happens to
  contain what NSE prints, which renaming it would have broken silently) and the
  Swisscanto gold ETF, whose Yahoo symbol carries a market suffix (`ZGLDUS.SW`)
  the catalogue's `ZGLDUS` did not match.
- A file was refused outright when a publisher's own cross-check did not
  reconcile, which blocked the asset. iShares' 0–1 Year Treasury Bond ETF came
  back Invalid over 48 distributions of **zero**, declared through 2021–22 when
  a fund of one-year treasuries paid nothing: its Distributions sheet lists them
  as 0 and its price history prints 0 against the same dates, so the file is
  exactly consistent -- but a zero is not stored as a dividend, so the check
  counted them as missing. A backtest reads one thing from a file, the value
  path, and whether the publisher's bookkeeping ties out says nothing about
  whether that path is sound. Such a check is now a note carrying its own
  numbers ("the file says 238, its rows give 190 (48 out)") for the user to
  judge. What still makes a file unusable is decided on the series itself: no
  values at all, or a scale break in the path (an unrecorded split).
- Select Assets went on showing `To download` for a fund whose files were
  already imported. The badge kept its own copy of the name comparison, which
  still failed on AMFI's shortened scheme names after the matcher stopped doing
  so, so it claimed the gilt files had not arrived. There is now one rule, in
  `matching.js`, and both callers use it. Where a file's name cannot tell two
  plans of one fund apart, two things settle it: a fund has no NAVs before it
  existed, so a series starting before a plan's inception is not that plan; and
  if a file still fits two picked datasets, neither is counted as held and the
  rows say why, rather than reporting data that may not be in hand.
- Three AMFI gilt NAV files read fine but landed in "not matched to an asset",
  under a fund the catalogue lists. AMFI's export names the scheme
  `ICICI Prudential Gilt Fund - Growth`; the catalogue spells it
  `ICICI Prudential Gilt Fund - Regular Plan - Growth`. The missing qualifier is
  in the middle, so neither name contains the other and no pass could see it. A
  last pass now matches a scheme named with less than the catalogue spells out:
  every word the file gives must appear in the entry, which leaves the fund's
  Regular and Direct entries standing -- and since both are the same asset, the
  asset is certain even though the plan is not. A match names an asset, never an
  instrument, and every value a run reads comes from the file, so two plans
  standing together cannot put the wrong NAVs into a backtest. Where candidates
  do not agree on one asset, the file stays unmatched and Select Assets names
  the entries it could have been, rather than silently taking the first.
- The allocation and drift charts drew a saved result against whatever Select
  Assets happens to be set to now, rather than against the assets the run was
  made with. They read the live catalogue straight from `allocation.js` and
  indexed each row by it. While the two agreed, nothing showed; once imports
  persisted, a stored run could be viewed against a different selection -- after
  a reload, or just by ticking an asset without running again. With fewer picks
  than the run had, a series went missing and the colours shifted; with more,
  every row was read past its end, and one undefined value turned the whole
  scale into `NaN`, so the drift chart drew nothing at all. Both charts now take
  the run's own assets, in the order its rows are in, and a chart handed series
  that do not line up says so on its face instead of coming up blank.
- A plan whose first contribution falls after the run's first year-end -- a
  savings rate starting at 0% with no lumpsum -- showed that year as an
  allocation of nothing: every asset its whole target below target, and, because
  total drift was taken as the sum of the overweights and nothing was overweight,
  a total drift of 0%. The one row with no portfolio in it read as the
  best-behaved row in the table, in the drift chart, the table and the CSV
  alike. Allocation and drift now begin at the first month the portfolio held
  something, and say which month that is; the x axis counts from there. Total
  drift is now half the sum of the absolute drifts, the same figure whenever the
  weights total 100% but one that cannot report a portfolio far from its targets
  as being at them. A year before the first rupee also showed its multiple of
  what went in as `NaN×`; it now shows nothing.
- Checking whether a stored reading of a file is still current no longer loads
  the WebAssembly module to ask. It is answered against the build the page last
  saw, so a reload stays free of the engine, which was the point of keeping the
  metadata apart from the bytes; a build that reads files differently is noticed
  the first time the module loads for some other reason.
- Unticking an asset in one region unticked it in the others. `Gold` is an asset
  in India, the US and Global alike, and the pick was kept under its name.
- A reference series that covers none of the run no longer falls back to the
  shortest history available. Picking the first in the list quietly cut a
  hundred-year index down to the six years the newest rate sheet covers.
- Picks that share no dates at all -- a fund whose history ended before
  another's began -- said "−11.0 years" and ran anyway. Select Assets now says
  which two series clash, and Run says there is no period.
- A series from a publisher that quotes several markets and prints no currency
  (Tiingo, WSJ, Yahoo) was treated as rupees. It now takes the currency of the
  region its asset is in, and says that it assumed one.
- The contribution window no longer sticks to a period that has since moved:
  until a month is set by hand, it is the run's own.
