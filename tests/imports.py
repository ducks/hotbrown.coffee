"""Synthetic portable exports, including unknown channels and repeated offsets."""
import hashlib
import json
import os
import sqlite3
import subprocess
import unittest
import workflow


class Imports(unittest.TestCase):
    start = workflow.Journal.start
    stop = workflow.Journal.stop
    req = workflow.Journal.req
    save = workflow.Journal.save
    lot = workflow.Journal.lot
    roast = workflow.Journal.roast

    def setUp(self):
        tmp = workflow.tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = workflow.Path(tmp.name)
        self.db = self.dir / 'lab.sqlite'
        with sqlite3.connect(self.db) as db:
            db.executescript(workflow.Path('migrations/001.sql').read_text())
        self.archive_dir = self.dir / 'archive'
        self.raw = self.archive_dir / 'raw'
        self.raw.mkdir(parents=True)
        logs = []
        for n in range(1,4):
            start = f'2026-01-0{n}T12:00:00Z'
            log = dict(id=n,batch_no=40+n,machine='/machine/7/',start_timestamp=start,
                       profile_name='SECRET profile',share_uuid='SECRET token',start_weight=50,
                       drop_timestamp=start.replace('12:00','12:05'),dryend_event_msec=90000,
                       firstcrack_event_msec=240000 if n!=3 else None,first_comment='SECRET notes')
            points=[dict(msec=0,bt=50,fan=31,unknown=81,tc1=1,log='/logs/'+str(n)+'/'),
                    dict(msec=1000,bt=51,heat=12),dict(msec=1000,bt=53),dict(msec=1100,bt=None)]
            (self.raw/f'{n}.json').write_text(json.dumps(log))
            (self.raw/f'{n}-points.json').write_text(json.dumps(points))
            keys='profile profile_id end drop dry_end first_crack first_crack_event roasted_weight coffee_name coffee comments cupping_score sensor_config events machine_name'.split()
            row=dict.fromkeys(keys)
            row.update(id=str(n),machine_id='7',batch=40+n,start=start,green_weight=50,
                       profile_name='SECRET profile',metrics=dict.fromkeys('duration_ms drying_ms browning_ms development_ms development_ratio weight_loss weight_loss_ratio'.split()))
            logs.append(row)
        (self.archive_dir/'roasts.json').write_text(json.dumps(logs))
        self.manifest()
        from unittest.mock import patch
        patcher=patch.dict(os.environ,ROEST_ARCHIVE=str(self.archive_dir))
        patcher.start()
        self.addCleanup(patcher.stop)
        self.start()

    def manifest(self):
        hashes={str(p.relative_to(self.archive_dir)):hashlib.sha256(p.read_bytes()).hexdigest()
                for p in self.archive_dir.rglob('*.json') if p.name!='manifest.json'}
        (self.archive_dir/'manifest.json').write_text(json.dumps(dict(source='roest',schema=1,sha256=hashes)))

    def cli(self,*args,success=True):
        run=subprocess.run([os.getenv('BIN','target/debug/hotbrown'),*args],env=dict(os.environ,DB_PATH=str(self.db)),capture_output=True,text=True)
        self.assertEqual(run.returncode==0,success,run.stderr)
        return run.stdout

    def pick(self, *ids, status=200):
        return self.req('/import/selected', dict(machine='7',source='archive',**{'pick_'+str(i):'on' for i in ids}),status)

    def test_scope_and_replay(self):
        self.assertIn('41',self.cli('preview','--machine','7','--since','2026-01-01','--until','2026-01-01'))
        self.cli('import','--machine','7','--since','2026-01-01',success=False)
        self.cli('import','--machine','7','--batches','40-43',success=False)
        self.cli('import','--machine','8','--id','1',success=False)
        self.pick(status=400)
        self.pick(999,status=400)
        self.assertNotIn('Batch 41',self.req('/roasts'))
        self.cli('import','--machine','7','--id','1')
        self.cli('import','--machine','7','--batches','42-43','--confirm-unit-g')
        self.assertIn('already present',self.cli('import','--machine','7','--batches','41-43'))
        self.assertIn('Already imported',self.req('/import/preview',dict(machine='7',source='archive',batches='41')))
        with sqlite3.connect(self.db) as db:
            self.assertEqual(3,db.execute('select count(*) from captures').fetchone()[0])
            self.assertEqual(2,db.execute('pragma user_version').fetchone()[0])
        self.assertEqual(self.req('/roasts/r1/points'),(self.raw/'1-points.json').read_text())
        for path in ('/imports','/roasts/r1/metadata','/roasts/r1/points','/roasts/r1/data.csv'):
            self.assertIn('Log in', self.req('/journal/edit'+path,public=True))
        self.req('/journal/edit/import/selected',{},401,True)
        journal=self.req('/')
        self.assertEqual(journal.count("class='batch-card'"),3)
        self.assertIn("name='pick_r1'",journal)
        self.assertNotIn('>Roasts</a>',journal)
        self.assertIn('>Table</button>',journal)
        self.assertEqual(self.req('/roasts'),journal)
        self.assertNotIn("class='batch-card'",self.req('/',public=True))
        r=json.loads(self.req('/roasts/r1/data.json'))['record']
        self.assertEqual(r['events']['first'],240000)
        self.assertNotIn('Airflow',r['units'])
        self.assertEqual([s['values'].get('RoR') for s in r['samples']],[None,60,None,None])
        self.assertEqual(r['samples'][0]['values']['unknown'],81)
        self.assertIn('excluded',self.req('/overlay?pick_r1=1&pick_r3=1&align=first'))

    def test_checksums_and_identity(self):
        f=self.raw/'2.json'
        f.write_text(f.read_text().replace('/machine/7/','/machine/8/'))
        self.pick(1,2,status=400)
        self.manifest()
        self.pick(1,2,status=400)
        self.assertNotIn('Batch 41',self.req('/roasts'))

    def test_weights_and_groups(self):
        self.pick(1,2)
        self.req('/lab/weights',dict(r1_green='50',r1_roasted='41.5',r1_unit='g',r2_green='50',r2_roasted='-2',r2_unit='g'),400)
        self.assertIsNone(json.loads(self.req('/roasts/r1/data.json'))['record']['roasted'])
        self.req('/lab/annotate',dict(key='r1',roasted='51',unit='g'),400)
        self.req('/lab/annotate',dict(key='r1',green='NaN',unit='g'),400)
        self.req('/lab/taste',dict(key='r1',date='2025-01-01',tasting='early'),400)
        self.assertIn('17.00%',self.req('/lab/weights',dict(r1_green='50',r1_roasted='41.5',r1_unit='g')))
        self.req('/lab/annotate',dict(key='r1',origin='Guatemala',notes='SECRET'))
        self.assertIn('17.00%',self.req('/roasts/r1'))
        self.req('/lab/taste',dict(key='r1',date='2026-01-07',tasting='SECRET taste'))
        self.lot()
        self.roast()
        self.req('/lab/study',dict(id=0,question='What changed?',pick_r1=1,pick_m2=1))
        self.req('/lab/study',dict(id=0,question='Another?',pick_r1=1))
        self.req('/lab/join',dict(id=1,key='r2',action='add'))
        self.assertIn('pick_r2=1',self.req('/studies?id=1'))
        self.assertIn('Guatemala',self.req('/overlay?pick_m2=1&pick_r1=1&align=drop'))
        self.assertIn('What changed?',self.req('/roasts/r1'))
        self.assertIn('Another?',self.req('/roasts/r1'))

    def test_bulk_visibility(self):
        self.pick(1,2,3)
        self.lot()
        self.roast()
        path='/lab/visibility'
        selected=dict(pick_m2='on',pick_r1='on',pick_r2='on')
        self.req('/journal/edit'+path,dict(selected,confirm='public'),401,True)
        self.req(path,selected,400)
        self.req(path,dict(confirm='public'),400)
        self.req(path,dict(selected,confirm='public',pick_r999='on'),400)
        self.req('/roasts/r1',status=404,public=True)
        self.req('/e/2',status=404,public=True)
        self.req('/lab/publish',dict(key='r2',finding='Keep me',public_profile='My profile'))
        self.req('/lab/annotate',dict(key='r1',notes='SECRET',origin='Test origin',name='Goro',supplier='Example supplier'))
        self.req(path,dict(selected,confirm='public'))
        public=self.req('/journal/',public=True)
        self.assertEqual(public.count("class='batch-card'"),3)
        self.assertNotIn('data-all',public)
        self.assertIn('Keep me',public)
        self.assertIn('My profile',public)
        self.assertIn('<h2>Test origin · Goro</h2>',public)
        self.assertIn('Roast no. <span>1</span>',public)
        self.assertNotIn('R1 Test origin',public)
        for page in [public,self.req('/roasts/r1',public=True),self.req('/roasts/r1')]:
            for fragment in ['class="lab-tabs"','src="/theme.js"','href="/site.css"','Goro','Example supplier']:
                self.assertIn(fragment,page)
        coffee=json.loads(self.req('/roasts/r1/data.json',public=True))['record']['coffee']
        self.assertEqual(coffee['supplier'],'Example supplier')
        self.assertNotIn('SECRET',public)
        self.assertNotIn('SECRET',self.req('/roasts/r1/data.json',public=True))
        self.req('/roasts/r3',status=404,public=True)
        self.req('/e/2',public=True)
        self.req(path,dict(selected,confirm='public'))
        self.req(path,dict(selected,confirm='private'))
        self.req('/e/2',status=404,public=True)
        self.req('/roasts/r2/data.csv',status=404,public=True)
        self.assertNotIn('batch-card',self.req('/journal/',public=True))
        self.req('/lab/publish',dict(key='r1'))
        self.req('/roasts/r1',public=True)
        self.save('publish',parent=2)
        self.req('/e/2',public=True)

    def test_static_publication(self):
        self.pick(1,2)
        self.req('/lab/annotate',dict(key='r1',notes='SECRET'))
        self.req('/lab/publish',dict(key='r1',finding='Released batch',public_profile='Shared setup'))
        binary=workflow.Path(os.getenv("BIN","target/debug/hotbrown")).resolve()
        def export():
            subprocess.run([binary,"static"],check=True,cwd=self.dir,env=dict(os.environ,DB_PATH=str(self.db),PUBLIC_FONTS="0"))
        export()
        site=self.dir/'target/site'
        register=(site/'equipment/roest/index.html').read_text()
        self.assertIn("href='/roasts/r1/'",register)
        self.assertNotIn('/roasts/r2',register)
        self.assertNotIn('SECRET',register)
        self.assertNotIn('Mean weight loss',register)
        self.req('/lab/annotate',dict(key='r1',origin='SECRET origin',green='999',unit='g'))
        self.assertNotIn('SECRET',self.req('/equipment/roest/',public=True))
        self.assertIn('Released batch',(site/'journal/index.html').read_text())
        self.assertNotIn('/journal/edit',(site/'journal/index.html').read_text())
        self.assertIn('Shared setup',(site/'profiles/index.html').read_text())
        self.assertFalse((site/'roasts/r2').exists())
        for file in ('index.html','data.json','data.csv'):
            self.assertNotIn('SECRET',(site/'roasts/r1'/file).read_text())
        self.req('/lab/withdraw',dict(key='r1'))
        export()
        self.assertFalse((site/'roasts/r1').exists())
        self.assertNotIn('/roasts/r1',(site/'equipment/roest/index.html').read_text())

    def test_snapshot_and_revocation(self):
        self.pick(1,2)
        for url in ['/imports','/weights','/studies','/roasts/r1','/roasts/r1/data.csv','/roasts/r1/data.json']:
            self.req(url,status=404,public=True)
        self.req('/lab/publish',{},404,True)
        self.req('/import/preview',{},404,True)
        pair='/overlay?pick_r1=1&pick_r2=1&align=first'
        self.req('/lab/annotate',dict(key='r1',origin='Guatemala',notes='SECRET',hypothesis='SECRET'))
        self.req('/lab/publish',dict(key='r1',finding='First report'))
        self.req(pair,status=404,public=True)
        self.req('/lab/publish',dict(key='r2',finding='Second report'))
        self.req('/lab/annotate',dict(key='r1',origin='SECRET change'))
        for url in ['/',pair,'/roasts','/roasts/r1','/roasts/r1/data.csv','/roasts/r1/data.json']:
            body=self.req(url,public=True)
            self.assertNotIn('SECRET',body)
            self.assertNotIn('unknown',body)
        self.assertIn('Guatemala',self.req('/roasts/r1',public=True))
        self.assertIn('First report',self.req('/journal/',public=True))
        for ext in ['points','metadata']:
            self.req('/roasts/r1/'+ext,status=404,public=True)
        self.req('/lab/withdraw',dict(key='r1'))
        self.req(pair,status=404,public=True)
        self.req('/roasts/r1/data.csv',status=404,public=True)
        self.assertNotIn('First report',self.req('/journal/',public=True))


if __name__ == '__main__':
    unittest.main()
