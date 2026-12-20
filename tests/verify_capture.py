"""Opt-in local audit of the initial private import. No writes or remote access."""
import json
import os
import sqlite3
from pathlib import Path

root = Path(os.environ["ROEST_ARCHIVE"])
db = Path(os.getenv("DB_PATH","hotbrown.sqlite")).resolve()
with sqlite3.connect(db.as_uri()+"?mode=ro",uri=True) as con:
    assert con.execute("pragma integrity_check").fetchone()==("ok",)
    captures=con.execute("""select external_id,batch,record,raw_metadata,raw_samples
        from captures where source='ROEST' and (? IS NULL OR machine=?)
        order by batch""", (os.getenv("ROEST_MACHINE"),)*2).fetchall()
    captures=[row for row in captures if (root/f'raw/{row[0]}.json').is_file()]
    assert len(captures)==10
    start=captures[0][1]
    assert [row[1] for row in captures]==list(range(start,start+10))
    total=duplicates=0
    for external,batch,record,meta,points in captures:
        assert meta==(root/f'raw/{external}.json').read_bytes()
        assert points==(root/f'raw/{external}-points.json').read_bytes()
        data=json.loads(record)
        assert data['started'].startswith('2026-12-17')
        assert data['green']==50 and data['roasted'] is None
        rows=json.loads(points)
        assert len(rows)==len(data['samples'])
        for a,b in zip(rows,data['samples']):
            assert a['msec']==b['ms']
            for raw,channel in [('bt','Bean'),('et','Environment'),('heat','Heater'),('fan','Fan'),('rpm','Drum speed'),('airflow','Airflow')]:
                assert a.get(raw)==b['values'].get(channel)
        total+=len(rows)
        duplicates+=len(rows)-len({x['msec'] for x in rows})
    assert total==3095 and duplicates==48
    print('Verified 10 originals, 3095 samples and 48 repeated offsets.')
