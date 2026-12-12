#!/usr/bin/env python3
"""Re-download the datasets whose download really is one address.

Of the eleven publishers the Series download page offers, most hand over a file
only after a form is filled in, which is what the bookmarklets are for. Three
just serve the file: iShares, per fund; SPDR Gold; and Nasdaq's index export,
per index. Their addresses are already in `src/portfolio-engine/tree.json`,
beside the fund they belong to, under a link whose label ends "(Excel)" -- so
this reads them from there rather than keeping a second list to drift out of
step.

Nasdaq's address has to name the last day it covers, and that date is held in
the tree as a `{today}` token, because a real date written there freezes: it
read 2026-09-28 for ten weeks and every download in that time stopped on 28
September. `freshen` fills the tokens in at fetch time, the same way guide.js
does for the page. See src/portfolio-engine/freshen.js.

Every answer is checked before it is written. A publisher that is unhappy, or
behind a bot check, replies with an HTML page and HTTP 200, and an unattended
fetch would file those few hundred bytes as the fund's price history. Nothing is
written unless it looks like the spreadsheet it claims to be; iShares' own .xls
is SpreadsheetML, so XML counts and only HTML is turned away.

Dry run unless --apply is given.

    python3 scripts/refresh-direct.py ~/Workspace/xfina-labs-data
    python3 scripts/refresh-direct.py ~/Workspace/xfina-labs-data --apply
"""
import argparse, datetime as dt, hashlib, json, os, re, shutil, sys, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
TREE = os.path.join(HERE, '..', 'src', 'portfolio-engine', 'tree.json')
# Where each publisher's files live in the data folder.
FOLDER = {'ishares': 'ishares', 'spdrgold': 'spdr', 'nasdaqIndex': 'nasdaq'}
UA = ('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 '
      '(KHTML, like Gecko) Chrome/131.0 Safari/537.36')
MIN_BYTES = 10_000


def freshen(url, today=None):
    """Fill in the date tokens the tree holds. Mirrors src/portfolio-engine/freshen.js.

    Local date, not UTC: these publishers mean their own calendar day.
    """
    d = today or dt.date.today()
    out = (url.replace('{today}', d.isoformat())
              .replace('{todayMdy}', '%02d/%02d/%d' % (d.month, d.day, d.year))
              .replace('{todayEnd}', str(int((d + dt.timedelta(days=1) - dt.date(1970, 1, 1)).days) * 86400)))
    # WSJ's row count, which has to grow with the range or the file is cut short.
    out = re.sub(r'\{daysSince:(\d{4})-(\d{2})-(\d{2})\}',
                 lambda m: str((d - dt.date(int(m.group(1)), int(m.group(2)), int(m.group(3)))).days + 1), out)
    if '{' in out:
        raise SystemExit('unknown token in a stored address: ' + out)
    return out


def targets(tree):
    """(publisher, fund, label, url) for every stored link that is a file."""
    out, seen = [], set()
    def walk(o):
        if isinstance(o, dict):
            how = o.get('how')
            if how in FOLDER:
                for l in o.get('links') or []:
                    url = l.get('url', '')
                    if not l.get('label', '').rstrip().endswith('(Excel)'):
                        continue
                    if url in seen:
                        continue
                    seen.add(url)
                    out.append((how, o.get('name') or o.get('ticker') or '?', l['label'], freshen(url)))
            for v in o.values():
                walk(v)
        elif isinstance(o, list):
            for v in o:
                walk(v)
    walk(tree)
    return out


def looks_like_a_spreadsheet(body):
    """Why this is not a spreadsheet, or None if it is."""
    if len(body) < MIN_BYTES:
        return 'only %d bytes' % len(body)
    head = body.lstrip(b'\xef\xbb\xbf')[:512].lstrip()
    low = head.lower()
    if low.startswith(b'<!doctype html') or low.startswith(b'<html') or b'<body' in low:
        return 'an HTML page, not a file'
    if head.startswith(b'PK\x03\x04'):
        return None                      # xlsx
    if head.startswith(b'\xd0\xcf\x11\xe0'):
        return None                      # the older OLE2 .xls
    if head.startswith(b'<?xml'):
        return None                      # SpreadsheetML, which is what iShares sends
    if b',' in head or b';' in head:
        return None                      # a plain CSV
    return 'an unrecognised %r' % head[:24]


def name_from(headers, url, fallback):
    cd = headers.get('content-disposition') or ''
    m = re.search(r'filename\*?=(?:UTF-8\'\')?"?([^";]+)', cd)
    if m:
        return os.path.basename(m.group(1).strip())
    m = re.search(r'[?&]fileName=([^&]+)', url)
    if m:
        return m.group(1) + '.xls'
    return fallback


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('root', help='the data folder, e.g. ~/Workspace/xfina-labs-data')
    ap.add_argument('--apply', action='store_true', help='write the files; otherwise only fetch and report')
    ap.add_argument('--only', help='substring of a fund name, to do one of them')
    a = ap.parse_args()
    root = os.path.abspath(os.path.expanduser(a.root))
    if not os.path.isdir(root):
        sys.exit('no such folder: ' + root)
    with open(TREE) as fh:
        tree = json.load(fh)

    jobs = targets(tree)
    if a.only:
        jobs = [j for j in jobs if a.only.lower() in j[1].lower()]
    if not jobs:
        sys.exit('nothing to do')
    print('%d file addresses in tree.json%s\n' % (len(jobs), '' if a.apply else '  (dry run)'))

    new = same = changed = bad = 0
    for how, fund, label, url in jobs:
        try:
            req = urllib.request.Request(url, headers={'User-Agent': UA, 'Accept': '*/*'})
            with urllib.request.urlopen(req, timeout=90) as r:
                body = r.read()
                headers = {k.lower(): v for k, v in r.headers.items()}
        except (urllib.error.URLError, urllib.error.HTTPError, TimeoutError) as e:
            print('  !  %-44s %s' % (fund[:44], e))
            bad += 1
            continue
        why = looks_like_a_spreadsheet(body)
        if why:
            print('  !  %-44s refused: %s' % (fund[:44], why))
            bad += 1
            continue
        fn = name_from(headers, url, '%s.xls' % re.sub(r'\W+', '-', fund))
        dest = os.path.join(root, FOLDER[how], fn)
        got = hashlib.sha256(body).hexdigest()
        if os.path.exists(dest):
            with open(dest, 'rb') as fh:
                if hashlib.sha256(fh.read()).hexdigest() == got:
                    print('  =  %-44s %s unchanged' % (fund[:44], fn[:34]))
                    same += 1
                    continue
            # The name carries no date, so the two copies cannot sit side by
            # side. What has just been fetched is the publisher's file as it
            # stands, so that takes the plain name and the copy already held
            # moves under the day it was last written -- whoever imports the
            # folder then reads the current one, and the older stays readable.
            held = os.path.join(root, FOLDER[how],
                                dt.date.fromtimestamp(os.path.getmtime(dest)).isoformat(), fn)
            print('  ~  %-44s %s  (held copy -> %s)'
                  % (fund[:44], fn[:30], os.path.relpath(os.path.dirname(held), root)))
            changed += 1
            if a.apply:
                os.makedirs(os.path.dirname(held), exist_ok=True)
                if not os.path.exists(held):
                    shutil.move(dest, held)
        else:
            print('  +  %-44s %s (%.1f MB)' % (fund[:44], fn[:34], len(body) / 1e6))
            new += 1
        if a.apply:
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, 'wb') as fh:
                fh.write(body)

    print('\n%d new, %d newer than the copy held, %d unchanged, %d refused%s'
          % (new, changed, same, bad, '' if a.apply else '  -- nothing written, this was a dry run'))
    if changed and a.apply:
        print('The copy that was held moved under the day it was written; the plain name is now '
              'the publisher\'s current file.')


if __name__ == '__main__':
    main()
