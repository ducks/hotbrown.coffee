"""Review the static concepts with a local Chromium and chromedriver."""
import base64,json,subprocess,time,tempfile
from urllib.request import Request,urlopen
from pathlib import Path

def api(path,data=None):
    req=Request('http://127.0.0.1:19515'+path,None if data is None else json.dumps(data).encode(),{'Content-Type':'application/json'})
    return json.load(urlopen(req))['value']

with tempfile.TemporaryDirectory() as tmp:
    proc=subprocess.Popen(['chromedriver','--port=19515'],stdout=subprocess.DEVNULL)
    try:
        time.sleep(.5)
        caps={'goog:chromeOptions':{'args':['--headless','--disable-gpu','--user-data-dir='+tmp]}}
        sid='/session/'+api('/session',{'capabilities':{'alwaysMatch':caps}})['sessionId']
        def js(script):return api(sid+'/execute/sync',{'script':script,'args':[]})
        for name in ['industrial','publication','instrument','']:
            for w,h in [(1440,960),(390,844)]:
                api(sid+'/goog/cdp/execute',{'cmd':'Emulation.setDeviceMetricsOverride','params':{'width':w,'height':h,'deviceScaleFactor':1,'mobile':False}})
                api(sid+'/url',{'url':'http://127.0.0.1:8790/'+name})
                time.sleep(.22)
                print(name,w,js("return [document.body.scrollWidth,document.documentElement.scrollWidth,...Array.from(document.fonts).map(f=>f.status),...Array.from(document.images).map(i=>i.naturalWidth)]"))
                file=Path('concepts',name,'preview.png') if name and w>500 else Path('target',name+str(w)+'.png')
                file.write_bytes(base64.b64decode(api(sid+'/screenshot')))
                subprocess.run(['magick',str(file),'-resize','740x500',str(Path('target',name+str(w)+'-small.png'))],check=True)
                if name=='instrument':
                    assert js("document.querySelectorAll('button')[2].click();return document.querySelector('#unit').textContent")=='Recipe / aroma / flavor'
        urlopen(Request('http://127.0.0.1:19515'+sid,method='DELETE')).close()
    finally:
        proc.terminate()
        proc.wait()
