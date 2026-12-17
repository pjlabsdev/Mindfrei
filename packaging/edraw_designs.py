#!/usr/bin/env python3
"""Liest die Designvorlagen und Farbschemata von EdrawMind (Contents/Config) und schreibt
crates/core/src/edraw/data.rs.  Aufruf: python3 packaging/edraw_designs.py /Applications/EdrawMind.app/Contents/Config > crates/core/src/edraw/data.rs"""
import re,sys,json
import xml.etree.ElementTree as ET
D=sys.argv[1]
def load(f): return ET.parse(f'{D}/{f}').getroot()
themes=load('PresetThemes.xml'); colors=load('PresetThemeColors.xml'); effects=load('PresetThemeEffects.xml'); shapes=load('PresetThemeShape.xml'); texts=load('PresetThemeTexts_mac.xml')
C={}
for tc in colors.findall('ThemeColor'):
    cs=tc.find('ColorScheme'); C[tc.get('ID')]={'name':tc.get('Name'),'cn':tc.get('NameU'),'acc':[cs.get(f'Accent{i}')[-6:] for i in range(1,11)]}
E_={e.get('ID'):e for e in effects.findall('ThemeEffect')}
S={e.get('ID'):e for e in shapes.findall('ThemeShape')}
T={e.get('ID'):e for e in texts.findall('ThemeText')}
def col(c):
    if c is None: return None
    d={}
    for k in ('ThemeColor','Tint','Shade','V'):
        if c.get(k) is not None: d[k]=c.get(k)
    return d
def fmt(sf):
    if sf is None: return None
    if sf.get('Inherit')=='1': return 'inherit'
    o={}
    ff=sf.find('FillFormat')
    if ff is not None and ff.get('Type'):
        o['fill']=ff.get('Type')
        if ff.get('Type')=='Solid': o['fc']=col(ff.find('Color'))
        else: o['stops']=[col(s.find('Color')) for s in ff.findall('Stop')]; o['dir']=ff.get('Direction')
    lf=sf.find('LineFormat')
    if lf is not None:
        w=lf.find('LineWeight'); o['lw']=w.get('V') if w is not None else None
        r=lf.find('Rounding'); 
        if r is not None: o['round']=r.get('V')
        p=lf.find('LinePattern')
        if p is not None: o['pat']=p.get('ID')
        lfill=lf.find('LineFill')
        if lfill is not None and lfill.get('Type'): o['lc']=col(lfill.find('Color'))
        ea=lf.find('EndArrow')
        if ea is not None: o['arrow']=ea.get('ID')
    hd=sf.find('HandDrawn')
    if hd is not None: o['hand']=1
    sh=sf.find('Shadow')
    if sh is not None: o['shadow']=1
    return o
out=[]
for th in themes.findall('Theme'):
    tid=th.get('ID'); e=E_[th.find('ThemeEffect').get('V')]; s=S[th.find('ThemeShape').get('V')]; t=T[th.find('ThemeText').get('V')]
    me=e.find('MapEffect'); sfs=[fmt(x) for x in me.findall('ShapeFormat')]
    tcs=[col(x.find('Color')) for x in e.find('TextColors').findall('TextColor')]
    bg=e.find('Background'); bgc=col(bg.find('Color')) if bg.find('Color') is not None else None
    re_=e.find('RainbowEffect'); rb=re_.get('Rainbow')
    cyc=re_.find('.//CycleNumber'); normal=re_.find('Normal')
    tops=[x.get('Style') for x in s.find('ShapeScheme').findall('Topic')]
    other={x.tag:x.get('Style') for x in s.find('ShapeScheme') if x.tag!='Topic'}
    con=[(x.get('Style'),x.get('Thickness')) for x in s.find('ConntScheme').findall('Connector')]
    fonts=[(x.get('FontName'),x.get('FontSize'),x.get('Flag')) for x in t.find('FontSchemeLst').findall('FontScheme')]
    out.append(dict(id=tid,name=th.get('Name'),palette=th.find('ThemeColor').get('V'),rainbow=rb,cycle=cyc.get('Number') if cyc is not None else None,normal=col(normal.find('Color')) if normal is not None else None,bg=bgc,bgmode=bg.get('Mode'),tops=tops,other=other,con=con,sf=sfs,text=tcs,fonts=fonts))
DATA={"themes":out,"colors":C}

d=DATA
PAL_DE={1:'Wellen',2:'Traum',3:'Engel',4:'Spiegelung',5:'Wohlstand',6:'Glanz',7:'Frieden',8:'Wirklichkeit',9:'Lieblich',10:'Üppig',11:'Hoffnung',12:'Blüte',13:'Anmut',14:'Leidenschaft',15:'Ruhe',16:'Fluss',17:'Ombré',18:'Schlucht',19:'Alltag',20:'Vintage',21:'Melodie',22:'Nähe',23:'Duft',24:'Gezeiten',25:'Elemente',26:'Aspekt',27:'Markant',28:'Veilchen',29:'Erröten',30:'Licht',31:'Mild',32:'Mode',33:'Heiter',34:'Fröhlich',35:'Zuckerwatte',36:'Vitalität',37:'Subtropen',38:'Schleier',39:'Vielfarbig',40:'Cyber',41:'Kaki',42:'Weinberg',43:'Flieder',44:'Lebhaft',45:'Regenbogen',46:'Neuer Stil',47:'Gemischt',48:'Reich',49:'Azur',50:'Brise',51:'Leuchtfarben'}
SPECIAL={'88':'Standard','87':'Wissen','73':'Modern','94':'Dreifarbig','89':'Zeitachse','90':'Papierbogen','75':'Schwarzgold','76':'Minimalismus','77':'Frische','78':'Waldluft','79':'Sommertag','83':'Rosé','84':'Süße','85':'Sahne','82':'Violett','86':'Farbenfroh','91':'Standard dunkel','93':'Wissen dunkel','92':'Dreifarbig dunkel','74':'Modern dunkel','80':'Science-Fiction','81':'Kontrastfarben'}
OLD_THEMES={'Papier','Nacht','Klar','Ozean','Wald','Sonne','Pastell','Business','Mono','Graphit','Neon','Mitternacht','Morandi','Frisch','Koralle','Lavendel','Skizze','Tafel','Blaupause','Retro','Nordisch','Bonbon','Kontrast','Espresso'}
def paint(c):
    if not c: return 'P::NONE'
    tc=c.get('ThemeColor'); tint=int(float(c.get('Tint','0'))); shade=int(float(c.get('Shade','0')))
    if tc is not None:
        return f'P::t({tc}, {tint}, {shade})'
    v=c['V'][1:]
    if len(v)==6: v='ff'+v
    return f'P::fixed(0x{v})'
SHAPE={'1':1,'2':2,'3':3,'4':4,'5':5,'6':6,'7':7,'8':8,'9':9,'10':10,'11':11,'13':13,'24':24}
def level(t,i,shape):
    x=t['sf'][i] if i<len(t['sf']) else None
    if not isinstance(x,dict): x={}
    fill='P::NONE'; fill2='P::NONE'
    if x.get('fill')=='Solid': fill=paint(x.get('fc'))
    elif x.get('fill') in ('Linear','Radial','Gradient'):
        st=x.get('stops') or []
        if st: fill=paint(st[0]); fill2=paint(st[-1])
    line=paint(x.get('lc')) if x.get('lc') else 'P::NONE'
    lw=float(x.get('lw') or 0) if x.get('lc') else 0.0
    rnd=float(x.get('round') or 0)
    text=paint(t['text'][i]) if i<len(t['text']) else 'P::NONE'
    return f"L {{ shape: {shape}, fill: {fill}, fill2: {fill2}, line: {line}, lw: {lw:.2f}, round: {rnd:.1f}, text: {text}, hand: {str(bool(x.get('hand'))).lower()}, shadow: {str(bool(x.get('shadow'))).lower()} }}"
names=set(); out=[]
for t in d['themes']:
    tid=t['id']
    n=SPECIAL.get(tid) or PAL_DE[int(t['palette'])]
    base=n; k=2
    while n in names or n in OLD_THEMES: n=f'{base} {k}'; k+=1
    names.add(n)
    tops=t['tops']+[t['tops'][-1]]*4
    fl=t['other'].get('Floating','1')
    lv=[level(t,0,tops[0]),level(t,1,tops[1]),level(t,2,tops[2]),level(t,3,tops[3]),level(t,4,fl)]
    edges=[]
    for k2 in range(3):
        st,th=t['con'][k2]; x=t['sf'][9+k2] if isinstance(t['sf'][9+k2],dict) else {}
        edges.append(f"E {{ style: {st}, taper: {str(th!='0').lower()}, w: {float(x.get('lw') or 1):.2f}, col: {paint(x.get('lc'))} }}")
    def bx(i):
        x=t['sf'][i] if isinstance(t['sf'][i],dict) else {}
        fill=paint(x.get('fc')) if x.get('fill')=='Solid' else 'P::NONE'
        line=paint(x.get('lc')) if x.get('lc') else 'P::NONE'
        return f"B {{ fill: {fill}, line: {line}, lw: {float(x.get('lw') or 1):.2f}, round: {float(x.get('round') or 0):.1f}, dash: {str(bool(x.get('pat'))).lower()} }}"
    st=t['other'].get('SummaryTopic','1')
    fs=[float(f[1]) for f in t['fonts']]
    fonts=[fs[0],fs[1],fs[2],fs[4] if len(fs)>4 else fs[1],fs[6] if len(fs)>6 else fs[2]]
    bgm=t['bgmode']
    bg = 'P::fixed(0xffffffff)' if bgm=='0' else ('P::fixed(0xfff9f6ee)' if bgm=='150' else paint(t['bg']))
    out.append(f"""    D {{ id: {tid}, name: "{n}", palette: {t['palette']}, rainbow: {str(t['rainbow']=='1').lower()}, cycle: {int(t['cycle'] or 10)}, bg: {bg}, paper: {str(bgm=='150').lower()},
        levels: [{', '.join(lv)}],
        edges: [{', '.join(edges)}],
        boundary: {bx(7)}, sum_line: {bx(8)}, sum_topic: {level(t,6,st)},
        callout: {level(t,5,'1')}, relation: {bx(12)},
        fonts: [{', '.join(f'{v:.1f}' for v in fonts)}] }},""")
pal=[]
for k,v in d['colors'].items():
    acc=', '.join('0x'+a for a in v['acc'])
    pal.append(f'    Pal {{ id: {k}, name: "{PAL_DE[int(k)]}", en: "{v["name"]}", acc: [{acc}] }},')
print("// Erzeugt aus den Programmdateien von EdrawMind 12 (Config/PresetTheme*.xml) mit packaging/edraw_designs.py – nicht von Hand ändern.")
print("use super::{B, D, E, L, P, Pal};")
print("pub static DESIGNS: &[D] = &[")
print('\n'.join(out)); print("];")
print("pub static PALETTES: &[Pal] = &[")
print('\n'.join(pal)); print("];")
