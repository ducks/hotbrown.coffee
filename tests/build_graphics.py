"""Build the HB study library. Only Python's standard library is required."""
import xml.etree.ElementTree as ET
from math import cos, sin, radians
from pathlib import Path
from html import escape
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(__file__).resolve().parents[1] / 'concepts/hb/library'
out = root / 'assets'
out.mkdir(exist_ok=True, parents=True)
K, P, O, B = '#181817', '#F4F1E8', '#E85A24', '#58382A'
marks = []
for filename in ('mark.svg', 'mark-white.svg'):
    source = ET.parse(root.parents[1]/filename).getroot()
    assert source.get('viewBox') == '0 0 322 320'
    shape = source.find('{http://www.w3.org/2000/svg}path')
    marks.append(f'<path fill="{shape.get("fill")}" fill-rule="{shape.get("fill-rule")}" d="{shape.get("d")}"/>')
catalog = []

def rect(x,y,w,h,c=K):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{c}"/>'

def disc(x,y,r,c=K):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}"/>'

def ring(x,y,r,w,c=K):
    return f'<circle cx="{x}" cy="{y}" r="{r}" stroke="{c}" stroke-width="{w}" fill="none"/>'

def path(d,c=K):
    return f'<path d="{d}" fill="{c}"/>'

def rule(d,w=2,c=K):
    return f'<path d="{d}" stroke="{c}" stroke-width="{w}" fill="none"/>'

def text(x,y,value,size=24,c=K,display=False):
    font = "Dialogue, 'TAN - DIALOGUE PROLOGUE', 'Liberation Sans', sans-serif" if display else 'Liberation Mono, monospace'
    return f'<text x="{x}" y="{y}" font-family="{font}" font-size="{size}" fill="{c}">{escape(value)}</text>'

def mark(x,y,size,reverse=False):
    return f'<g transform="translate({x} {y}) scale({size/322})">{marks[int(reverse)]}</g>'

def add(key,title,notes,art,w=1200,h=600,physical=None):
    dims = f'width="{physical[0]}mm" height="{physical[1]}mm"' if physical else f'width="{w}" height="{h}"'
    svg = f'''<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {w} {h}" {dims} role="img">
<title>{title}</title>
<desc>{escape(notes)}</desc>
{art}
</svg>
'''
    standalone=svg
    if physical:
        standalone=svg.replace('</desc>',"""</desc>
<style>@font-face{font-family:Dialogue;src:local('TAN - DIALOGUE PROLOGUE Regular'),url('../../../fonts/regular.woff2') format('woff2')}</style>""")
    (out/(key+'.svg')).write_text(standalone)
    catalog.append((key,title,notes,physical,svg))

# Repeatable fields. The reference diameter is ten units, the ring is one unit.
field = rect(0,0,1200,600,P)
for j in range(3):
    for i in range(6):
        x,y=100+200*i,100+200*j
        field+=ring(x,y,90,20)
        if (i+j)%3==0:
            field+=disc(x,y,40,O if (i,j)==(2,1) else K)
        elif (i+j)%3==1:
            field+=rect(x-80,y-10,160,20)
add('circular-register','Circular register','Six by three tangent circles. Diameter 200, ring 20, center 80. Three states advance one column per row.',field)

def bands(w,h):
    return ''.join(rect(0,h*i*i/100,w,h*(2*i+1)/100*.76) for i in range(10))

add('thermal-bands','Thermal bands','Ten horizontal intervals start at the squares of 0 through 9 percent of the height. Ink occupies 76% of each interval.',rect(0,0,1200,600,P)+bands(1200,600))
wave=rect(0,0,1200,600,K)
for i in range(4):
    x=150+i*300
    for r in [18,54,90,126]:
        wave+=rule(f'M{x-r} 300a{r} {r} 0 0 {1-i%2} {2*r} 0',18,O if i==3 else P)
    wave+=rect(x-144,328 if i%2==0 else 254,288,18,P)
add('transfer','Heat transfer','Four 300-unit bays. Alternating upper and lower arcs use radii 18, 54, 90 and 126 with a constant 18-unit stroke.',wave)

art=rect(0,0,1200,600,P)
for i in range(7):
    x=150+150*i
    art+=ring(x,300,138,24,B if i==6 else K)
add('overlap','Overlapping fields','Seven rings of diameter 300, advanced by half a diameter. A 24-unit stroke keeps the intersections open.',art)

art=rect(0,0,1200,600,P)
for i in range(10):
    r=60-i*6
    art+=f'<rect x="{120*i}" y="60" width="120" height="480" rx="{r}" fill="{K}"/>'
    art+=f'<rect x="{120*i+12}" y="72" width="96" height="456" rx="{max(0,r-12)}" fill="{P}"/>'
add('chamber-transition','Chamber transition','Ten 120-unit chambers. The outer radius decreases by six units per step while the wall stays at 12.',art)

art=rect(0,0,1200,600,P)+rect(600,0,600,600)
for i in range(6):
    x=100+i*200
    a,b=(K,P) if i<3 else (P,K)
    art+=path(f'M{x-100} 300a100 100 0 0 1 200 0Z',a)
    art+=rect(x-100,320,200,20,a)
    art+=path(f'M{x-100} 360a100 100 0 0 0 200 0Z',a)
    art+=disc(x,360,45,b)
add('counterspace','Positive and negative','Six bays invert at the central axis. Lower chambers have circular knockouts of radius 45. A 20-unit bridge runs between two equal gaps.',art)

art=rect(0,0,1200,600,K)
for i in range(12):
    x=50+100*i
    h=60+36*(i if i<6 else 11-i)
    art+=rect(x-40,300-h,80,2*h,P)
    art+=disc(x,300-h,40,P)+disc(x,300+h,40,P)
    art+=rect(x-40,290,80,20,K)
add('distribution','Heat distribution','Twelve round-ended columns on 100-unit centers mirror across the vertical axis. A 20-unit interruption separates the halves. Abstract pattern only.',art)

art=rect(0,0,1200,600,P)
for i in range(4):
    x=150+i*300
    art+=disc(x,300,150)
    art+=disc(x,300,120,P)
    art+=f'<g transform="rotate({i*45} {x} 300)">'+path(f'M{x-120} 300a120 120 0 0 1 240 0Z')+'</g>'
add('quarter-turn','Change of state','Four adjacent circular apertures rotate a filled semicircle by 45 degrees per step. Outside diameter 300, wall 30.',art)

# Frames have a transparent aperture and overlay directly on source material.
for key,color,title in [('paper',P,'Paper specimen frame'),('carbon',K,'Carbon specimen frame')]:
    ink=K if color==P else P
    art=f'<path fill-rule="evenodd" fill="{color}" d="M0 0H800V800H0Z M80 400a320 320 0 1 0 640 0a320 320 0 1 0-640 0"/>'
    art+=ring(400,400,339,2,ink)
    for angle in range(0,360,15):
        art+=f'<g transform="rotate({angle} 400 400)">'+rect(398,32 if angle%90==0 else 51,4,36 if angle%90==0 else 14,ink)+'</g>'
    add('specimen-'+key,title,'Transparent circular opening centered at 400,400 with radius 320. Alignment ticks every 15 degrees. Place above a square image.',art,800,800)

art=rect(0,0,1200,240,P)
for i in range(101):
    x=60+10.8*i
    art+=rect(round(x-1,2),56,2,74 if i%10==0 else 44 if i%5==0 else 23)
    if i%10==0:
        art+=text(round(x-9*len(str(i)),2),176,str(i),30)
art+=rect(59,52,1082,4)
add('linear-scale','Linear scale','Unitless 0 to 100. The endpoints lie at x = 60 and 1140. Every tenth position is labeled. Each interval occupies 10.8 units.',art,1200,240)

art=rect(0,0,1000,600,K)
for i in range(101):
    angle=i*1.8-90
    art+=f'<g transform="rotate({angle} 500 500)">'+rect(498,60,4,74 if i%10==0 else 48 if i%5==0 else 24,P)+'</g>'
    if i%10==0:
        x=500+315*sin(radians(angle))
        y=500-315*cos(radians(angle))
        art+=text(round(x-10*len(str(i)),1),round(y+10,1),str(i),34,P)
art+=rule('M60 532H940',4,P)
add('arc-scale','Semicircular scale','Unitless 0 to 100. Pivot 500,500 and outer radius 440. Each unit advances 1.8 degrees clockwise. No reading is implied.',art,1000,600)

# Identification plates and stationery use blank write-in fields.
def blank(x,y,w,label,ink=K):
    return text(x,y,label,22,ink)+rect(x,y+56,w,2,ink)

def titleline(label,x,y,width,size,ink=K):
    return text(x,y,label,size,ink,True).replace('<text ',f'<text textLength="{width}" lengthAdjust="spacingAndGlyphs" ')

def plate(reverse):
    bg,ink=(K,P) if reverse else (P,K)
    art=rect(0,0,900,500,bg)
    art+=mark(36,36,105,reverse)+titleline('HOT BROWN',166,139,447,78,ink)
    art+=text(677,76,'LABORATORY',23,ink)+text(677,111,'EQUIPMENT',23,ink)
    art+=rect(36,176,828,12,ink)
    art+=blank(36,239,491,'INSTRUMENT',ink)+blank(560,239,304,'ASSET ID',ink)
    art+=blank(36,350,491,'MODEL',ink)+blank(560,350,304,'SERIAL',ink)
    art+=text(36,464,'DEPARTMENT OF APPLIED BEAN THERMODYNAMICS',22,ink)
    return art
add('equipment','Equipment plate','90 × 50 mm. A 36-unit inset surrounds two field columns. Set instrument, model and identifiers before printing.',plate(False),900,500,(90,50))
add('service','Equipment plate · reversed','90 × 50 mm. Use light lettering on carbon. Set the blank fields digitally or use an opaque paint pen.',plate(True),900,500,(90,50))

for reverse in [False,True]:
    art=rect(0,0,1050,1485,P)+mark(60,60,116)
    art+=titleline('Hot Brown',202,170,349,76)
    art+=text(660,102,'DEPARTMENT OF APPLIED',23)+text(660,138,'BEAN THERMODYNAMICS',23)
    art+=rect(60,214,930,5)
    title='Roast Mortem' if reverse else 'Experiment report'
    art+=titleline(title,60,392,685 if reverse else 920,112)
    if reverse:
        art+=rect(60,462,930,552)
        for i in range(5):
            x=153+186*i
            art+=ring(x,738,82,19,P)+disc(x,738,54,P if i<4 else O)
    else:
        art+='<g transform="translate(60 463)">'+bands(930,550)+'</g>'
    art+=blank(60,1110,570,'EXPERIMENT ID')+blank(660,1110,330,'ROAST DATE')
    art+=blank(60,1250,930,'RESEARCH QUESTION' if not reverse else 'OUTCOME')
    art+=rect(60,1370,930,8)+text(60,1425,'HOTBROWN.COFFEE',23)+text(765,1425,'LABORATORY COPY',23)
    add('mortem-cover' if reverse else 'report-cover',title+' cover','A4 portrait. Five design units per millimeter. The press margin is 12 mm. Replace the blank reference fields before issue.',art,1050,1485,(210,297))

for green in [True,False]:
    art=rect(0,0,1000,1500,P)+mark(55,55,144)+titleline('HOT BROWN',233,194,703,120)
    art+=rect(55,257,890,10)
    art+=text(55,324,'GREEN ROOM' if green else 'BROWN ROOM',34)
    art+=text(669,324,'HOTBROWN.COFFEE',30)
    for i in range(4):
        x=166+222*i
        art+=ring(x,531,99,22,K if green else B)
        if not green:
            art+=path(f'M{x-88} 531a88 88 0 0 0 176 0Z',B)
    art+=blank(55,748,890,'ORIGIN / PRODUCER')
    art+=blank(55,903,418,'GREEN LOT' if green else 'EXPERIMENT ID')+blank(518,903,427,'NET MASS (g)')
    art+=blank(55,1058,418,'PROCESS' if green else 'ROAST DATE')+blank(518,1058,427,'VARIETY' if green else 'BREW FROM')
    art+=blank(55,1213,890,'STORAGE' if green else 'TASTING NOTES')
    art+=rect(55,1353,890,24,K if green else B)+text(55,1430,'DEPARTMENT OF APPLIED BEAN THERMODYNAMICS',28)
    add('green-bag' if green else 'roasted-bag','Green coffee label' if green else 'Roasted coffee label','100 × 150 mm. Ten units per millimeter. Four open rings identify green stock. Filled lower chambers identify roasted stock even in one color.',art,1000,1500,(100,150))

guide="""# Hot Brown · supporting graphics / study set

Individual editable SVG files accompany this construction sheet. This is a draft library. The monogram is the only trademark. Do not isolate a pattern module as an independent logo. The website and journal have not adopted a direction.

## Construction

The original 322 × 320 px symbol has an outer wall approximately 31 pixels thick. Use diameter D and wall D/10 as the starting relationship for new patterns. The reference center is at D/2. Use straight horizontal cuts, tangent arcs and gaps at least one stroke wide where fields repeat. The six stationery files use the approved smooth near-black and white SVG paths at their original aspect ratio.

Use paper #F4F1E8 and near-black #181817. Safety orange #E85A24 marks a change. Coffee brown #58382A identifies material. For single-color printing map orange and brown to ink. Keep the distinction between positive and negative shapes. Check the resulting proof on the intended stock. Transparent openings are real voids. Leave them clear when placing imagery under frames.

## Use and editing

Open any SVG in a vector editor. Set the display face to the supplied TAN Dialogue Prologue Regular and measurements to Liberation Mono. The gallery loads TAN locally. Standalone SVG files use live text with system fallbacks. Install the licensed font locally for production and check the layout before outlining a copy. Font files are excluded. Replace field lines with typeset values or write on the printed sheet. White fields on dark plates require opaque marking.

The six stationery layouts specify physical dimensions. Print at 100% without page scaling. They are RGB design masters with no bleed or trim marks. Confirm stock, bleed, color conversion and minimum stroke with your printer. Bag labels are for laboratory identification. Check local retail requirements separately before commercial use.

The scales express geometry only. Map a known physical range and units before instrumentation use. A unitless diagram cannot establish sensor calibration. The abstract fields contain no experimental data. Use them on covers, dividers, labels, apparel or section breaks, away from measured plots.

## Individual construction notes

"""
parts=[]
for i,(key,title,notes,dimensions,svg) in enumerate(catalog):
    if i in [0,8,12]:
        section,label=[('fields','Repeat & transformation'),('instruments','Frames & scales'),('applications','Plates, covers & labels')][[0,8,12].index(i)]
        parts.append(f'<h2 id="{section}">{label}</h2>')
    guide+=f'- **{title}** · assets/{key}.svg — {notes}\n'
    image=svg if dimensions else f'<img loading="eager" src="assets/{key}.svg" alt="{escape(title)}">'
    parts.append(f'''<article id="{key}"><div class="proof">{image}</div>
    <h3>{title}</h3><p>{notes}</p><div class="links"><a href="assets/{key}.svg">Open SVG</a>
    <a href="assets/{key}.svg" download>Download</a></div></article>''')
(root/'construction.md').write_text(guide)
(root/'index.html').write_text('''<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Hot Brown / Graphic library</title>
<link rel="icon" href="../../mark.svg"><link rel="stylesheet" href="../common.css"><link rel="stylesheet" href="gallery.css"></head>
<body><header><a href="../">Homepage studies</a><span>Department of Applied Bean Thermodynamics</span></header>
<section><img class="logo" src="../../mark.svg" alt="HB"><h1>Graphic library</h1></section>
<nav><a href="#fields">Patterns</a><a href="#instruments">Frames & scales</a><a href="#applications">Applications</a>
<a href="construction.md">Construction notes</a><a class="download" download href="hot-brown-graphics.zip">All 18 SVGs / ZIP</a></nav>
<main>'''+''.join(parts)+'''</main><footer><a href="../">Homepage studies</a><a href="#">Back to top</a></footer></body></html>''')
with ZipFile(root/'hot-brown-graphics.zip','w',ZIP_DEFLATED) as package:
    package.write(root/'construction.md','construction.md')
    for key,*_ in catalog:
        package.write(out/(key+'.svg'),'assets/'+key+'.svg')
