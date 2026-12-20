"""Generate the standalone Corporate pages with shared navigation and metadata."""
from html import escape
from pathlib import Path
from string import Template

root = Path(__file__).resolve().parent
layout = Template((root / 'layout.html').read_text())
pages = {
    '': ('Hot Brown | Personal Coffee Roasting Laboratory',
         'A personal coffee roasting journal following green coffee from the roaster to the cup.'),
    'about/': ('About Hot Brown | A Home Roasting Journal',
         'Why I keep a coffee roasting journal, including the batches I would rather forget.'),
    'experiments/': ('Roast Experiments | Hot Brown',
         'The public archive of selected Hot Brown coffee roasts and tasting notes.'),
    'equipment/': ('Equipment | Hot Brown',
         'The equipment behind Hot Brown, starting with a ROEST sample roaster.'),
}
for slug, (title, description) in pages.items():
    base = '../' if slug else './'
    links = []
    for target in pages:
        if target:
            active = ' aria-current="page"' if slug == target else ''
            links.append(f'<a href="{base}{target}"{active}>{target.rstrip("/").title()}</a>')
    content = (root / (slug.rstrip('/') or 'home')).with_suffix('.html').read_text()
    dest = root.parents[1] / 'concepts/hb/corporate' / slug / 'index.html'
    dest.parent.mkdir(exist_ok=True)
    dest.write_text(layout.substitute(title=escape(title), description=escape(description),
                                      layout_attr=' data-layout="journal"' if slug else '',
                                      mark_class=' with-mark' if slug else '',
                                      slug=slug, base=base, nav=''.join(links), content=content))

# Preserve bookmarks to the retired guide pages.
for old, new in [('research', 'about'), ('method', 'equipment')]:
    dest = root.parents[1] / 'concepts/hb/corporate' / old / 'index.html'
    dest.parent.mkdir(exist_ok=True)
    dest.write_text(f'<!doctype html><html lang="en"><meta charset="utf-8"><title>Hot Brown</title>'
                    f'<meta name="robots" content="noindex"><meta http-equiv="refresh" content="0;url=../{new}/">'
                    f'<a href="../{new}/">{new.title()}</a></html>')
