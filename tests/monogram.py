"""Review the static concepts with a local Chromium and chromedriver."""
import base64,json,subprocess,time,tempfile
from urllib.request import Request,urlopen
from pathlib import Path

def api(path,data=None):
    req=Request('http://127.0.0.1:19517'+path,None if data is None else json.dumps(data).encode(),{'Content-Type':'application/json'})
    return json.load(urlopen(req))['value']

with tempfile.TemporaryDirectory() as tmp:
    proc=subprocess.Popen(['chromedriver','--port=19517'],stdout=subprocess.DEVNULL)
    try:
        time.sleep(.5)
        caps={'goog:chromeOptions':{'args':['--headless','--disable-gpu','--user-data-dir='+tmp]}}
        sid='/session/'+api('/session',{'capabilities':{'alwaysMatch':caps}})['sessionId']
        def js(script):return api(sid+'/execute/sync',{'script':script,'args':[]})
        for name in ['corporate','research','manufacturer','','library']:
            for w,h in [(1440,960),(390,844)]:
                api(sid+'/goog/cdp/execute',{'cmd':'Emulation.setDeviceMetricsOverride','params':{'width':w,'height':h,'deviceScaleFactor':1,'mobile':False}})
                api(sid+'/url',{'url':'http://127.0.0.1:8790/hb/'+name})
                time.sleep(.22)
                print(name,w,js("return [document.body.scrollWidth,document.documentElement.scrollWidth,...Array.from(document.fonts).map(f=>f.status),...Array.from(document.images).map(i=>i.naturalWidth)]"))
                file=Path('concepts/hb',name,'preview.png') if name and name!='library' and w>500 else Path('target',name+str(w)+'.png')
                file.write_bytes(base64.b64decode(api(sid+'/screenshot')))
                subprocess.run(['magick',str(file),'-resize','740x500',str(Path('target',name+str(w)+'-small.png'))],check=True)
                assert js("return document.documentElement.scrollWidth <= window.innerWidth")
                if name=='library':
                    assert js("return document.querySelectorAll('article').length")==18
                    assert js("return Array.from(document.images).every(i=>i.naturalWidth>0)")
                    assert js("return document.fonts.check('24px Dialogue')")
                    if w>500:
                        for anchor in ['equipment','report-cover','green-bag']:
                            js("document.getElementById('"+anchor+"').scrollIntoView()")
                            time.sleep(.1)
                            dest=Path('target',anchor+'.png')
                            dest.write_bytes(base64.b64decode(api(sid+'/screenshot')))
                            subprocess.run(['magick',str(dest),'-resize','740x500',str(Path('target',anchor+'-small.png'))],check=True)
                if name=='corporate':
                    assert js("return getComputedStyle(document.body).backgroundColor") == 'rgb(24, 24, 23)'
                    assert js("return getComputedStyle(document.querySelector('.flame')).display === 'none' && document.querySelector('.smoke').getBoundingClientRect().height > 0")
                    js("document.querySelector('#theme').click()")
                    assert js("return getComputedStyle(document.querySelector('.smoke')).display === 'none' && document.querySelector('.flame').getBoundingClientRect().height > 0")
                    Path('target', 'lit'+str(w)+'.png').write_bytes(base64.b64decode(api(sid+'/screenshot')))
                    api(sid+'/refresh',{})
                    time.sleep(.2)
                    assert js("return document.querySelector('.day').offsetWidth > 0 && document.querySelector('#theme').getAttribute('aria-pressed') === 'false'")
                    js("document.querySelector('#theme').click()")
                    assert js("return document.querySelector('.night').offsetWidth > 0")
                    titles, descriptions = set(), set()
                    for slug in ['', 'about/', 'experiments/', 'equipment/']:
                        if slug:
                            js("document.querySelector('nav a[href$=\"" + slug + "\"]').click()")
                            time.sleep(.22)
                        assert js("return location.pathname") == '/hb/corporate/'+slug
                        assert js("return document.querySelector('link[rel=canonical]').href") == 'https://hotbrown.coffee/'+slug
                        assert js("return document.querySelectorAll('h1').length === 1 && document.documentElement.scrollWidth <= window.innerWidth")
                        assert js("return document.querySelector('#theme').getAttribute('aria-pressed') === 'true'")
                        titles.add(js("return document.title"))
                        descriptions.add(js("return document.querySelector('meta[name=description]').content"))
                        assert js("return !!document.querySelector('header .with-mark')") == bool(slug)
                        if slug:
                            for ink in ['rgb(255, 255, 255)', 'rgb(24, 24, 23)']:
                                assert js("const m=getComputedStyle(document.querySelector('.department'),'::before');return m.backgroundColor==='"+ink+"' && m.maskImage.includes('mark.svg') && parseFloat(m.width)>30")
                                js("document.querySelector('#theme').click()")
                            assert js("return document.querySelector('nav [aria-current]').href === location.href")
                            imagefile = Path('target',slug[:-1]+str(w)+'-page.png')
                            imagefile.write_bytes(base64.b64decode(api(sid+'/screenshot')))
                            subprocess.run(['magick',str(imagefile),'-resize','740x500',str(imagefile).replace('.png','-small.png')],check=True)
                    assert len(titles)==len(descriptions)==4
                    js("document.querySelector('a.department').click()")
                    time.sleep(.2)
                    assert js("return location.pathname") == '/hb/corporate/'
                if name=='manufacturer':
                    assert js("document.querySelectorAll('button')[2].click();return document.querySelector('#caption').textContent")=='Observe · flavor & texture'
        urlopen(Request('http://127.0.0.1:19517'+sid,method='DELETE')).close()
    finally:
        proc.terminate()
        proc.wait()
