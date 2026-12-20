"""Review the static concepts with a local Chromium and chromedriver."""
import base64,json,subprocess,time,tempfile
from urllib.request import Request,urlopen
from pathlib import Path

def api(path,data=None):
    req=Request('http://127.0.0.1:19522'+path,None if data is None else json.dumps(data).encode(),{'Content-Type':'application/json'})
    return json.load(urlopen(req))['value']

with tempfile.TemporaryDirectory() as tmp:
    proc=subprocess.Popen(['chromedriver','--port=19522'],stdout=subprocess.DEVNULL)
    try:
        time.sleep(.5)
        caps={'goog:chromeOptions':{'args':['--headless','--disable-gpu','--user-data-dir='+tmp]}}
        sid='/session/'+api('/session',{'capabilities':{'alwaysMatch':caps}})['sessionId']
        def js(script):return api(sid+'/execute/sync',{'script':script,'args':[]})
        for w,h in [(1440,960),(390,844)]:
            api(sid+'/goog/cdp/execute',{'cmd':'Emulation.setDeviceMetricsOverride','params':{'width':w,'height':h,'deviceScaleFactor':1,'mobile':False}})
            api(sid+'/url',{'url':'http://127.0.0.1:8790/hb/layouts/'})
            time.sleep(.3)
            def inside(code):
                return js("const d=document.querySelector('iframe').contentDocument;"+code)
            for page in ['about','experiments','equipment','home']:
                if page!='about':
                    selector = '.department' if page=='home' else 'nav a[href$="'+page+'/"]'
                    inside("d.querySelector('"+selector+"').click()")
                    time.sleep(.24)
                assert inside("return d.body.dataset.page")==page
                for mode in ['original','journal','catalog','plates']:
                    js("document.querySelector('[data-mode="+mode+"]').click()")
                    time.sleep(.08)
                    assert inside("return d.body.dataset.layout")==mode
                    assert inside("return d.documentElement.scrollWidth<=d.defaultView.innerWidth && Array.from(d.images).every(i=>i.naturalWidth>0)"),(page,w,mode)
                    if page in ['about','home'] and mode!='original':
                        dst=Path('target',page+mode+str(w)+'.png')
                        dst.write_bytes(base64.b64decode(api(sid+'/screenshot')))
                        subprocess.run(['magick',str(dst),'-resize','740x500',str(dst).replace('.png','-small.png')],check=True)
                print(w,page,'ok')
            inside("d.querySelector('#theme').click()")
            js("document.querySelector('#home').click()")
            time.sleep(.25)
            assert inside("return d.body.dataset.page==='about' && d.body.dataset.layout==='plates'")
        urlopen(Request('http://127.0.0.1:19522'+sid,method='DELETE')).close()
    finally:
        proc.terminate()
        proc.wait()
