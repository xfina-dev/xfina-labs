#!/usr/bin/env python3
"""Put a folder of publisher downloads back into one folder per publisher.

The Portfolio Engine's bookmarklets ask for one folder per run, so every file of
a run lands flat in a folder named for the day. xfina-labs-data's own README
asks for something else -- one folder per publisher, files kept exactly as
downloaded, NSE Indices nested by index -- and this puts it back that way, as
often as it is run.

What it does NOT do: delete anything, overwrite anything, or rename a file.
A publisher's name is read out of the filename by `xfina` (`declared_range`
comes from there), so the names stay as the publisher wrote them. Files that
turn out to be wholly inside another file of the same instrument are moved to
`superseded/`, not removed; deleting them is the owner's call.

Dry run unless --apply is given.

    python3 scripts/tidy-data.py ~/Workspace/xfina-labs-data
    python3 scripts/tidy-data.py ~/Workspace/xfina-labs-data --apply
"""
import argparse, datetime as dt, hashlib, json, os, re, shutil, sys
from collections import defaultdict, namedtuple

# One file and where it ends up. `at` is the path to touch now, `rel` the place
# it is reported as, `size` taken while it is still readable.
Held = namedtuple('Held', 'at dest rel rng size inside')
Held.__new__.__defaults__ = (None,)

# A folder that is already a publisher's. The value is the name it should have:
# `nse` held ETF price history, which is a different publisher page from the
# index history, and `wsjm`/`investing.com` were only ever shorthand.
PUBLISHER_DIRS = {
    'amfi': 'amfi', 'nse': 'nse-etf', 'nse-etf': 'nse-etf', 'nse-indices': 'nse-indices',
    'mcx': 'mcx', 'tiingo': 'tiingo', 'wsjm': 'wsj', 'wsj': 'wsj', 'ishares': 'ishares',
    'msci': 'msci', 'nasdaq': 'nasdaq', 'rbi': 'rbi', 'six': 'six', 'spdji': 'spdji',
    'spdr': 'spdr', 'ssga': 'ssga', 'stooq': 'stooq', 'yahoo': 'yahoo',
    'investing.com': 'investing', 'investing': 'investing',
}
HOLDING = ('superseded', 'unknown')
SKIP_NAMES = {'.DS_Store', 'README.md', 'sources.json'}

def slug(s):
    return re.sub(r'-+', '-', re.sub(r'[^a-z0-9]+', '-', s.lower())).strip('-')

# (regex, publisher, group holding the instrument). Tried in order, on the
# filename alone, for files that are not already under a publisher's folder.
RULES = [
    (re.compile(r'^(?P<i>.+?)_Historical_(TR|PR)_\d{8}to\d{8}', re.I), 'nse-indices', 'i'),
    (re.compile(r'^nse-indices_(?P<i>[a-z0-9-]+)_tri_', re.I), 'nse-indices', 'i'),
    (re.compile(r'^\d{2}-\d{2}-\d{4}-TO-\d{2}-\d{2}-\d{4}-(?P<i>[A-Z0-9]+)-EQ-N', re.I), 'nse-etf', 'i'),
    (re.compile(r'^Quote-Equity-(?P<i>[A-Z0-9]+)-EQ-', re.I), 'nse-etf', 'i'),
    (re.compile(r'^(?P<i>.+?)_\d{4}-\d{2}-\d{2}_to_\d{4}-\d{2}-\d{2}\.tiingo\.csv$', re.I), 'tiingo', 'i'),
    (re.compile(r'^(?P<i>.+?)_\d{4}-\d{2}-\d{2}_to_\d{4}-\d{2}-\d{2}\.wsj\.csv$', re.I), 'wsj', 'i'),
    (re.compile(r'SpotMarket_\d{8}_\d{4}\.xls', re.I), 'mcx', None),
    (re.compile(r'^EODHist_\d{8}-\d{8}_(?P<i>\S+?)\.', re.I), 'nasdaq', 'i'),
    (re.compile(r'MSCI', re.I), 'msci', None),
    (re.compile(r'^iShares-', re.I), 'ishares', None),
    (re.compile(r'US_GLD_Archive', re.I), 'spdr', None),
    (re.compile(r'^navhist-.*spy', re.I), 'ssga', None),
    (re.compile(r'PerformanceGraphExport', re.I), 'spdji', None),
    (re.compile(r'^historical_values_', re.I), 'six', None),
    (re.compile(r'^(?P<i>.*?)\s*NAV_\d{4}-\d{2}-\d{2}_to_\d{4}-\d{2}-\d{2}', re.I), 'amfi', 'i'),
    (re.compile(r'Historical NAV Data', re.I), 'amfi', None),
    (re.compile(r'^(?P<i>[a-z0-9.]+)_us_d\.csv$', re.I), 'stooq', 'i'),
    (re.compile(r'^(?P<i>[A-Z0-9.]+)\.SW_[A-Za-z]{3}-\d{2}-\d{4}_to_', re.I), 'yahoo', 'i'),
    (re.compile(r'^Download Data - |Historical Data\.csv$|Price History\.csv$', re.I), 'investing', None),
]

# The date range a filename declares, so a file wholly inside another can be
# found. Same sources `xfina` reads it from, same formats.
RANGES = [
    (re.compile(r'^(?P<i>.+?)_Historical_(TR|PR)_(?P<a>\d{8})to(?P<b>\d{8})', re.I), '%d%m%Y'),
    (re.compile(r'^(?P<a>\d{2}-\d{2}-\d{4})-TO-(?P<b>\d{2}-\d{2}-\d{4})-(?P<i>[A-Z0-9]+)-EQ-N', re.I), '%d-%m-%Y'),
    (re.compile(r'^(?P<i>.+?)_(?P<a>\d{4}-\d{2}-\d{2})_to_(?P<b>\d{4}-\d{2}-\d{2})', re.I), '%Y-%m-%d'),
    (re.compile(r'^EODHist_(?P<a>\d{8})-(?P<b>\d{8})_(?P<i>\S+?)\.', re.I), '%Y%m%d'),
    # MSCI: "892400 - MSCI ACWI Index  - FULL - 1998-12-31 - 2026-12-11  - Monthly.xlsx".
    # The frequency belongs in the instrument: MSCI only serves daily for the
    # last four years, so a 3YR daily file is not an older copy of the full
    # monthly one and must not be read as sitting inside it.
    (re.compile(r'^(?P<code>\d+) - (?P<i>.+?)\s+- (?:FULL|\d+YR) - '
                r'(?P<a>\d{4}-\d{2}-\d{2}) - (?P<b>\d{4}-\d{2}-\d{2})\s+- (?P<freq>\w+)', re.I), '%Y-%m-%d'),
]

# A browser downloading the same file twice names the second copy "... (1).xlsx". The suffix sits between the
# publisher's name and the extension, where it breaks every pattern that reads a range off the end of the name,
# so the file ends up with no instrument and no range -- and a file with no range is never compared against any
# other, which is how an "EODHist_..._XNDX (1).xlsx" stayed in place while the copy beside it was retired. The
# suffix is read past here. Files are still moved under the name they really have: this only affects matching.
DUP = re.compile(r' \((\d+)\)(?=\.[^.]*$)')


def plain(name):
    """The name as the publisher wrote it, without a browser's " (1)"."""
    return DUP.sub('', name)


def declared(name):
    name = plain(name)
    for pat, fmt in RANGES:
        m = pat.match(name)
        if not m:
            continue
        g = m.groupdict()
        try:
            a = dt.datetime.strptime(g['a'], fmt).date()
            b = dt.datetime.strptime(g['b'], fmt).date()
        except ValueError:
            continue
        if a <= b:
            # AMFI writes "<scheme> NAV_<from>_to_<to>": the NAV is the word
            # before the range, not part of the scheme's name.
            inst = re.sub(r'[\s_-]*NAV$', '', g.get('i', '').strip(), flags=re.I).strip(' -_')
            if g.get('freq'):
                inst = '%s %s' % (inst, g['freq'])
            return inst, (a, b)
    return None, None

def classify(rel, name):
    """(publisher, instrument) for one file, or (None, None) if unrecognised."""
    name = plain(name)
    top = rel.split(os.sep)[0] if os.sep in rel else ''
    if top in PUBLISHER_DIRS:
        pub = PUBLISHER_DIRS[top]
        inst, _ = declared(name)
        if pub != 'nse-indices':
            return pub, None
        if inst:
            return pub, slug(inst)
        # already nested under its index, e.g. nse-indices/nifty-50/...
        parts = rel.split(os.sep)
        m = re.match(r'^nse-indices_(?P<i>[a-z0-9-]+)_tri_', name, re.I)
        if m:
            return pub, slug(m.group('i'))
        return pub, (slug(parts[1]) if len(parts) > 2 else None)
    for pat, pub, grp in RULES:
        m = pat.search(name)
        if m:
            inst = (m.groupdict().get(grp) if grp else None) or None
            return pub, (slug(inst) if inst and pub == 'nse-indices' else None)
    return None, None

def digest(path):
    h = hashlib.sha256()
    with open(path, 'rb') as fh:
        for block in iter(lambda: fh.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()

def walk(root):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d != '.git']
        for fn in filenames:
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root)
            if fn in SKIP_NAMES or rel.split(os.sep)[0] in HOLDING:
                continue
            yield full, rel, fn

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('root')
    ap.add_argument('--apply', action='store_true', help='move the files; otherwise only say what would move')
    ap.add_argument('--json', help='write the inventory here (default <root>/sources.json)')
    ap.add_argument('--prune', action='store_true',
                    help='with --apply, remove folders left holding nothing but a .DS_Store')
    a = ap.parse_args()
    root = os.path.abspath(os.path.expanduser(a.root))
    if not os.path.isdir(root):
        sys.exit('no such folder: ' + root)

    moves, stay, unknown, collide, dupe = [], [], [], [], []
    for full, rel, fn in walk(root):
        pub, inst = classify(rel, fn)
        if not pub:
            unknown.append((full, rel, fn))
            continue
        # Already under the right publisher, by that publisher's own name:
        # leave it exactly where it is, whatever it is nested in. Without this
        # a file kept under its run folder is seen as a fresh clash next time
        # and sinks one level deeper on every run. NSE Indices is the exception
        # -- its instrument folder is derived from the filename, so repeating
        # the rule puts the file in the same place every time.
        cur_top = rel.split(os.sep)[0] if os.sep in rel else ''
        if cur_top == pub and pub != 'nse-indices':
            stay.append(rel)
            continue
        dest_dir = os.path.join(root, pub, inst) if inst else os.path.join(root, pub)
        dest = os.path.join(dest_dir, fn)
        if os.path.abspath(dest) == os.path.abspath(full):
            stay.append(rel)
            continue
        if os.path.exists(dest):
            if digest(dest) == digest(full):
                dupe.append((full, rel, dest))
                continue
            # Same name, different content: two runs of a publisher whose own
            # filename states no range. Keep both, and keep the name, by
            # putting this one under the run it came from.
            run = rel.split(os.sep)[0] if os.sep in rel else 'root'
            dest = os.path.join(dest_dir, run, fn)
            collide.append((full, rel, dest))
            if os.path.exists(dest):
                continue
            moves.append((full, rel, dest, pub, inst))
            continue
        moves.append((full, rel, dest, pub, inst))

    def rp(p):
        return os.path.relpath(p, root)

    print('=== %s ===' % root)
    print('%d already in place, %d to move, %d identical copies, %d name collisions, %d unrecognised'
          % (len(stay), len(moves), len(dupe), len(collide), len(unknown)))

    by_pub = defaultdict(int)
    for _, _, _, pub, _ in moves:
        by_pub[pub] += 1
    if by_pub:
        print('\n--- moves by publisher ---')
        for pub in sorted(by_pub):
            print('  %-14s %3d' % (pub, by_pub[pub]))
    if collide:
        print('\n--- same name, different content: both kept, this one under its run ---')
        for _, rel, dest in collide:
            print('  %s  ->  %s' % (rel, rp(dest)))
    if dupe:
        print('\n--- identical copy already in place: source goes to superseded/ ---')
        for _, rel, dest in dupe[:10]:
            print('  %s  ==  %s' % (rel, rp(dest)))
        if len(dupe) > 10:
            print('  ... and %d more' % (len(dupe) - 10))
    if unknown:
        print('\n--- unrecognised: would go to unknown/ ---')
        for _, rel, fn in unknown:
            print('  %s' % rel)

    if a.apply:
        for full, rel, dest, pub, inst in moves:
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            shutil.move(full, dest)
        for full, rel, dest in dupe:
            d = os.path.join(root, 'superseded', 'duplicate', os.path.basename(full))
            os.makedirs(os.path.dirname(d), exist_ok=True)
            if not os.path.exists(d):
                shutil.move(full, d)
        for full, rel, fn in unknown:
            d = os.path.join(root, 'unknown', fn)
            os.makedirs(os.path.dirname(d), exist_ok=True)
            if not os.path.exists(d):
                shutil.move(full, d)
        print('\nmoved %d files, %d copies to superseded/, %d to unknown/'
              % (len(moves), len(dupe), len(unknown)))

    # Containment and the inventory, over where the files end up -- so a dry
    # run reports the tree as it would be, not as it is, and names the copy
    # that would actually be left behind.
    placed = defaultdict(list)
    for rel in stay:
        full = os.path.join(root, rel)
        pub, inst = classify(rel, os.path.basename(rel))
        name_inst, rng = declared(os.path.basename(rel))
        placed[(pub, inst or slug(name_inst or '') or '-')].append(
            Held(full, full, rel, rng, os.path.getsize(full)))
    for full, rel, dest, pub, inst in moves:
        name_inst, rng = declared(os.path.basename(dest))
        # `at` is where it is now: the destination once --apply has moved it,
        # the source while this is only a dry run.
        placed[(pub, inst or slug(name_inst or '') or '-')].append(
            Held(dest if a.apply else full, dest, rp(dest), rng, os.path.getsize(dest if a.apply else full)))

    # Strictly inside only. Two files stating the same range but holding
    # different bytes are not each other's spare copy -- an identical pair was
    # already caught by its hash above -- so neither is moved and both are named.
    contained, twins = [], []
    for key, v in placed.items():
        dated = [x for x in v if x.rng]
        for i, x in enumerate(dated):
            for j, y in enumerate(dated):
                if i == j:
                    continue
                if y.rng[0] <= x.rng[0] and x.rng[1] <= y.rng[1] and y.rng != x.rng:
                    contained.append(x._replace(inside=y.rel))
                    break
                if x.rng == y.rng and i < j:
                    twins.append((x.rel, y.rel))
    if twins:
        print('\n--- same range, different content: both left in place ---')
        for ra, rb in twins:
            print('  %s\n      and %s' % (ra, rb))
    if contained:
        print('\n--- wholly inside another file of the same instrument ---')
        for x in contained[:12]:
            print('  %s\n      is inside %s' % (x.rel, x.inside))
        if len(contained) > 12:
            print('  ... and %d more' % (len(contained) - 12))
        print('  %d files, %.2f MB' % (len(contained), sum(x.size for x in contained) / 1e6))
        moved = list(contained)
        if a.apply:
            moved, stuck = [], []
            for x in contained:
                # Two contained copies can carry the same name -- the same download taken twice, one of them
                # into a run folder. The first takes the plain name; the rest went silently nowhere before,
                # having already been reported as retired and counted as gone, so the folder kept a file the
                # run said it had dealt with. They go under the folder they came from instead.
                base = os.path.basename(x.at)
                d = os.path.join(root, 'superseded', 'contained', base)
                if os.path.exists(d):
                    sub = os.path.dirname(x.rel).replace(os.sep, '-') or 'held'
                    d = os.path.join(root, 'superseded', 'contained', sub, base)
                if os.path.exists(d):
                    stuck.append(x)
                    continue
                os.makedirs(os.path.dirname(d), exist_ok=True)
                shutil.move(x.at, d)
                moved.append(x)
            print('  moved %d to superseded/contained/ -- nothing deleted, that is yours to do' % len(moved))
            for x in stuck:
                print('  !  %s stays: superseded/contained/ already holds that name' % x.rel)

    gone = {x.at for x in moved} if contained else set()
    inv = {}
    for (pub, inst), v in sorted(placed.items()):
        live = [x for x in v if x.at not in gone]
        if not live:
            continue
        spans = sorted(x.rng for x in live if x.rng)
        gaps = []
        for n in range(1, len(spans)):
            prev = max(s0[1] for s0 in spans[:n])
            if spans[n][0] > prev + dt.timedelta(days=1):
                gaps.append({'after': str(prev), 'before': str(spans[n][0]),
                             'days': (spans[n][0] - prev).days - 1})
        inv['%s/%s' % (pub, inst)] = {
            'files': len(live),
            'bytes': sum(x.size for x in live),
            'from': str(spans[0][0]) if spans else None,
            'to': str(max(s0[1] for s0 in spans)) if spans else None,
            'undated': sum(1 for x in live if not x.rng),
            'gaps': gaps,
        }
    out = a.json or os.path.join(root, 'sources.json')
    doc = {'generated': dt.date.today().isoformat(),
           'note': 'Written by scripts/tidy-data.py in xfina-labs. A range is what the '
                   'filename declares, the same place xfina reads declared_range from; '
                   'undated counts files whose name states none.',
           'datasets': inv}
    if a.apply:
        with open(out, 'w') as fh:
            json.dump(doc, fh, indent=2, sort_keys=True)
            fh.write('\n')
        print('\nwrote %s (%d datasets)' % (rp(out), len(inv)))
    else:
        print('\nwould write %s (%d datasets)' % (rp(out), len(inv)))
    # Folders a run emptied: the per-day download folders, and the ones whose
    # name changed. Only ever a folder with no file of its own left in it.
    empties = []
    for dirpath, dirnames, filenames in os.walk(root, topdown=False):
        if os.path.abspath(dirpath) == root:
            continue
        rest = [f for f in filenames if f != '.DS_Store']
        if rest or [d for d in dirnames if os.path.isdir(os.path.join(dirpath, d))]:
            continue
        empties.append(dirpath)
    if empties:
        print('\n--- folders left empty ---')
        for d in empties:
            print('  %s%s' % (rp(d), '' if (a.apply and a.prune) else '   (--prune removes it)'))
        if a.apply and a.prune:
            for d in empties:
                ds = os.path.join(d, '.DS_Store')
                if os.path.exists(ds):
                    os.remove(ds)
                os.rmdir(d)
            print('  removed %d' % len(empties))

    holes = {k: v['gaps'] for k, v in inv.items() if v['gaps']}
    if holes:
        print('\n--- coverage gaps ---')
        for k in sorted(holes):
            for h in holes[k]:
                print('  %-34s %s .. %s  (%d days)' % (k[:34], h['after'], h['before'], h['days']))

if __name__ == '__main__':
    main()
