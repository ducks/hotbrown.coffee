"""Exercise both route groups with an isolated, synthetic journal."""
import json
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import tempfile
import time
import unittest
from urllib.error import HTTPError
from urllib.request import urlopen, Request, build_opener, HTTPCookieProcessor
from http.cookiejar import CookieJar
from urllib.parse import urlencode


def address():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return '127.0.0.1:%s' % sock.getsockname()[1]


class Journal(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.db = Path(tmp.name) / 'book.sqlite'
        self.start()

    def start(self,public_only=False):
        lab = address()
        self.archive = 'http://' + lab
        self.lab = self.archive+'/journal/edit'
        env = dict(os.environ, DB_PATH=str(self.db), LAB_ADDR=lab,
                   PUBLIC_ONLY=str(int(public_only)), LAB_HOSTS="127.0.0.1", PUBLIC_FONTS="0")
        env.pop("ROASTER", None)
        proc = subprocess.Popen([os.getenv("BIN", "target/debug/hotbrown")], env=env)
        self.proc = proc
        self.addCleanup(self.stop, proc)
        self.cookies=CookieJar()
        self.client=build_opener(HTTPCookieProcessor(self.cookies))
        for _ in range(250):
            try:
                self.req('/',public=True)
                break
            except OSError:
                time.sleep(.04)
        else:
            self.fail('server did not start')
        if not public_only:
            code=Path(str(self.db)+'.setup-code')
            data={'username':'test-owner','password':'only for testing 1234'}
            if code.exists():
                data.update(code=code.read_text().strip(),confirm=data['password'])
                path='/setup'
            else:
                path='/login'
            with self.client.open(self.archive+path,urlencode(data).encode()) as resp:
                self.assertTrue(resp.url.endswith('/journal/'))

    def stop(self, proc):
        proc.terminate()
        proc.wait(timeout=5)

    def req(self, path, data=None, status=200, public=False, headers=None):
        base = self.archive if public else self.lab
        if not public and path=='/':
            base=self.archive
            path='/journal/'
        body = None if data is None else urlencode(data).encode()
        try:
            with (urlopen if public else self.client.open)(Request(base+path, body, headers or {}), timeout=5) as resp:
                self.assertEqual(status, resp.status)
                return resp.read().decode()
        except HTTPError as err:
            with err:
                self.assertEqual(status, err.code, err.read())
            return ''

    def save(self, kind, status=200, **fields):
        return self.req('/save/'+kind, fields, status)

    def lot(self):
        self.save('lot', grams=1000, origin='Test <lot>', notes='SECRET', price='SECRET')

    def roast(self, status=200, **changes):
        fields = dict(parent=1, charge=200, date='2026-01-01', equipment='ROEST sample roaster',
                      drop=600, first=480, yellow=240, notes='SECRET', **{'yield':170})
        fields.update(changes)
        return self.save('roast', status, **fields)

    def test_roaster_default_and_history(self):
        self.lot()
        self.assertIn('ROEST sample roaster', self.req('/new'))
        self.assertIn('ROEST sample roaster', self.req('/equipment/', public=True))
        self.roast(equipment='Behmor')
        self.assertIn('Behmor', self.req('/e/2'))
        self.save('profile', parent=2, name='Earlier setup')
        self.assertIn('Behmor', self.req('/new/3'))

    def test_apparatus_routes_and_manual_consent(self):
        paths=['/equipment/','/equipment/whirly-bird/','/equipment/behmor/','/equipment/roest/']
        for path in paths:
            page=self.req(path,public=True)
            self.assertEqual(page,self.req(path.rstrip('/'),public=True))
            for link in paths:
                self.assertIn("href='"+link+"'",page)
            self.assertIn("href='"+path+"' aria-current='page'",page)
            self.assertIn('https://hotbrown.coffee'+path,page)
            if path!=paths[0]:
                self.assertIn('No published records yet.',page)
                self.assertNotIn("class='apparatus-stats'",page)
        self.req('/equipment/unknown/',status=404,public=True)
        self.lot()
        self.roast(equipment='Behmor')
        self.save('publish',parent=2)
        self.assertNotIn("href='/e/2'",self.req(paths[2],public=True))
        self.save('publish',parent=2,apparatus='BH-01',measured='yes')
        report=self.req(paths[2],public=True)
        self.assertIn("href='/e/2'",report)
        self.assertIn('200.0 g',report)
        self.assertNotIn('SECRET',report)
        self.assertNotIn("href='/e/2'",self.req(paths[3],public=True))
        self.save('review',parent=2,actual='Anomaly',failure='SECRET')
        self.save('publish',400,parent=2,apparatus='BH-01',measured='yes')
        self.save('publish',parent=2,apparatus='BH-01')
        self.assertNotIn('200.0 g',self.req(paths[2],public=True))
        self.save('withdraw',parent=2)
        self.assertIn('No published records yet.',self.req(paths[2],public=True))

    def test_whole_experiment(self):
        self.lot()
        page = self.roast(trace='60,100\n90,,SECRET\n120,125')
        for text in ['15.0%', '2:00 · 20.0%', '25.0', '&lt;lot&gt;', '170 g left']:
            self.assertIn(text, page)
        self.assertIn('800 g left', self.req('/green'))
        self.save('use', parent=2, grams=20)
        self.assertIn('150 g left', self.req('/brown'))
        self.save('use', 400, parent=2, grams=151)
        cup = self.save('taste', parent=2, date='2026-01-04', method='filter', assessment='SECRET')
        self.assertIn('Day 3', cup)
        self.save('review', parent=2, actual='SECRET', failure='fan issue')
        self.assertIn('fan issue', self.req('/failures'))
        self.req('/e/2', status=404, public=True)
        self.save('publish', parent=2, finding='Result', excerpt='cocoa')
        home=self.req('/',public=True)
        self.assertNotIn('class="intro"',home)
        self.assertNotIn('Result',home)
        self.assertIn('class="identity"',home)
        for path in ['/journal/', '/e/2']:
            report = self.req(path, public=True)
            self.assertNotIn('SECRET', report)
            self.assertIn('Result', report)
        self.save('withdraw', parent=2)
        self.req('/e/2', status=404, public=True)

    def test_invalid_writes(self):
        self.lot()
        for change in [dict(charge=0),dict(charge=1001),dict(first=900),dict(first=10),
                       dict(trace='1,NaN'),dict(trace='10,90\n9,92'),dict(trace='601,10'),
                       dict(date='bad'),{'yield':201},dict(parent=100)]:
            self.roast(400, **change)
        self.assertIn('1000 g left', self.req('/green'))
        self.roast()
        for attrs in [dict(date='2025-10-01'),dict(date='2026-01-02', body=6)]:
            self.save('taste',400,parent=2,method='test',assessment='ok',**attrs)

    def test_missing_and_comparison(self):
        self.lot()
        page = self.roast(first='',yellow='',**{'yield':0})
        self.assertIn('No temperature measurements',page)
        self.assertNotIn('Development',page)
        self.save('profile',parent=2,name='P1',hypothesis='Shorter')
        self.assertIn('Shorter', self.req('/new/3'))
        self.roast(profile=3,trace='1,95')
        self.assertIn('Weight loss history',self.req('/'))
        self.assertIn('HB-0002',self.req('/compare/4/2'))

    def test_inventory_tabs(self):
        for url, old, label in [('/inventory','/green','Green'),('/inventory/roasted','/brown','Roasted')]:
            page=self.req(url)
            self.assertEqual(page,self.req(old))
            self.assertIn("aria-current='page'>Inventory</a>",page)
            self.assertIn(f"href='/journal/edit{url}' aria-current='page'>{label}</a>",page)
            self.assertIn('>Profiles</a>',page)
            self.assertIn('>Anomalies</a>',page)
            self.req(url,status=404,public=True)

    def test_vector_identity(self):
        for public in [False, True]:
            page = self.req('/', public=public)
            self.assertIn('/mark-white.svg',page)
            for name in ('mark.svg', 'mark-white.svg'):
                self.assertIn('href="/'+name+'"', page)
                self.assertEqual(self.req('/'+name, public=public), (Path('static')/name).read_text())

    def test_public_lab(self):
        for tab in ('journal','experiments','profiles'):
            html=self.req('/'+tab+'/',public=True)
            self.assertIn(f"href='/{tab}/' aria-current='page'",html)
            self.assertNotIn("href='/journal/edit",html)
            self.assertIn("href='/login'",html)
        self.req('/lab/study',dict(id=0,question='SECRET',released_question='SECRET',released_summary='SECRET'))
        self.assertNotIn('SECRET',self.req('/experiments/',public=True))
        self.req('/lab/summary',dict(id=1,question='Question?',summary='Published answer'))
        self.req('/lab/study',dict(id=1,question='SECRET change'))
        page=self.req('/experiments/',public=True)
        self.assertIn('Published answer',page)
        self.assertNotIn('SECRET',page)
        self.req('/lab/unpublish',dict(id=1))
        self.assertNotIn('Published answer',self.req('/experiments/',public=True))

    def test_shared_site(self):
        self.assertEqual(self.req('/hb/',public=True),self.req('/',public=True))
        self.assertNotIn('Private journal', self.req('/',public=True))
        self.assertIn("href='/journal/edit/inventory'",self.req('/'))
        self.req('/weights',status=403,headers={'X-Forwarded-Host':'public.example'})
        self.start(public_only=True)
        self.assertNotIn('/journal/edit',self.req('/journal/',public=True))
        for path in ['/journal/edit','/journal/edit/weights','/journal/edit/export.json']:
            self.req(path,status=404,public=True)
        self.req('/journal/edit/save/lot',{},404,True)

    def test_owner_session(self):
        self.lot()
        self.roast()
        self.assertIn("class='batch-card'",self.req('/'))
        self.assertNotIn("class='batch-card'",self.req('/journal/',public=True))
        self.assertFalse(Path(str(self.db)+'.setup-code').exists())
        self.req('/setup',dict(username='other',password='replacement user'),401,True)
        self.req('/login',dict(username='test-owner',password='wrong'),401,True)
        token=next(iter(self.cookies))
        self.assertTrue(token.expires)
        self.assertIn('HttpOnly',token._rest)
        self.assertEqual(token._rest['SameSite'],'Strict')
        for path in ('/weights','/inventory','/export.csv','/export.json','/studies','/roasts/m2/data.json'):
            self.assertIn('Log in',self.req('/journal/edit'+path,public=True))
        self.req('/journal/edit/save/lot',{},401,True)
        self.req('/journal/edit/lab/weights',{},401,True)
        self.req('/logout',{},403,True,headers={'Origin':'https://foreign.invalid'})
        self.client.open(self.archive+'/logout',b'').close()
        self.assertFalse(list(self.cookies))
        self.assertNotIn("class='batch-card'",self.req('/journal/',public=True,headers={'Cookie':token.name+'='+token.value}))
        self.client.open(self.archive+'/login',urlencode(dict(username='test-owner',password='only for testing 1234')).encode()).close()
        self.assertIn("class='batch-card'",self.req('/'))
        with sqlite3.connect(str(self.db)+'.auth.sqlite') as auth:
            self.assertTrue(auth.execute('SELECT hash FROM owner').fetchone()[0].startswith('$argon2id$'))
            auth.execute('UPDATE sessions SET expires=0')
        self.assertNotIn("class='batch-card'",self.req('/'))

    def test_boundaries(self):
        for path in ['/export.csv','/export.json','/green','/data','/font/regular']:
            self.req(path,status=404,public=True)
        self.req('/save/lot',{},404,True)
        self.req('/save/lot',{},403,headers={'Origin':'https://foreign.invalid'})
        self.req('/weights',status=403,headers={'Host':'foreign.invalid'})

    def test_restore(self):
        self.lot()
        self.roast(trace='20,50,"test"\n30,52')
        original = self.req('/export.json')
        self.save('import',400,data=original)
        for ext in ['csv','json']:
            data = self.req('/export.'+ext)
            self.stop(self.proc)
            self.db = self.db.with_name(ext+'.sqlite')
            self.start()
            broken=json.loads(original)
            broken[-1]['fields']['charge']='99999'
            self.save('import',400,data=json.dumps(broken))
            self.assertEqual('[]',self.req('/export.json'))
            self.save('import',data=data)
            self.assertEqual(original,self.req('/export.json'))
        with sqlite3.connect(self.db) as live, sqlite3.connect(str(self.db)+'.bak') as backup:
            live.backup(backup)
            self.assertEqual(('ok',), backup.execute('pragma integrity_check').fetchone())
        self.stop(self.proc)
        self.db=Path(str(self.db)+'.bak')
        self.start()
        self.assertEqual(original,self.req('/export.json'))


if __name__ == '__main__':
    unittest.main()
