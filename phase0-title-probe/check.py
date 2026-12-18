import io, json, hashlib, posixpath, zipfile
from pathlib import Path
from xml.etree import ElementTree as ET
from itertools import combinations

def sha(data):
    return hashlib.sha256(data).hexdigest()


f = json.load(open('fixture.json'))
assert sha(Path('fixture.json').read_bytes()) == '7bcc88159e3be7b6f7f371558c14ec61c2a4a989c8ae64c2b564a1b26faccef3'
states = [f['state'],dict(f['state'], **{e['key']:e['text'] for e in f['edits']})]
proof = {}
for name in ['base','good','bad']:
    data = Path('native-'+name+'.json').read_bytes()
    assert data == Path('wasm-'+name+'.json').read_bytes()
    proof[name] = json.loads(data)
assert not proof['bad']['ok'] and proof['bad']['details']['widthDeficitEmu'] > 0
assert proof['bad']['code']=='TextOverflow' and 'value' not in proof['bad']
assert proof['good']['value']['changes']==f['edits']
slide = 'ppt/slides/slide1.xml'
r = '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}'
ns = {'p':'http://schemas.openxmlformats.org/presentationml/2006/main','a':'http://schemas.openxmlformats.org/drawingml/2006/main'}
def inspect(path,expected,frames):
    with zipfile.ZipFile(path) as z:
        assert z.testzip() is None and len(set(z.namelist()))==len(z.namelist())
        parts = {p:z.read(p) for p in z.namelist()}
    xml = {p:ET.fromstring(d) for p,d in parts.items() if p.endswith(('.xml','.rels'))}
    ct = xml['[Content_Types].xml']
    types = {n.attrib['PartName'][1:]:n.attrib['ContentType'] for n in ct if 'PartName' in n.attrib}
    defaults = {n.attrib['Extension']:n.attrib['ContentType'] for n in ct if 'Extension' in n.attrib}
    assert types[slide].endswith('.presentationml.slide+xml')
    assert all(p in types or p.split('.')[-1] in defaults for p in parts if p!='[Content_Types].xml')
    links = {}
    for rel,tree in xml.items():
        if not rel.endswith('.rels'): continue
        base = posixpath.dirname(posixpath.dirname(rel))
        owner = posixpath.join(base,posixpath.basename(rel)[:-5])
        assert not owner or owner in parts
        for node in tree:
            target = posixpath.normpath(posixpath.join(base,node.attrib['Target'])).lstrip('/')
            key = (owner,node.attrib['Id'])
            assert key not in links and target in parts and node.get('TargetMode')!='External'
            links[key]=(node.attrib['Type'].split('/')[-1],target)
    for owner,tree in xml.items():
        for node in tree.iter():
            for key,id_ in node.attrib.items():
                if key.startswith(r): assert (owner,id_) in links
    assert {'officeDocument','slideMaster','slideLayout','slide','theme'} <= {kind for kind,_ in links.values()}
    master,layout='ppt/slideMasters/slideMaster1.xml','ppt/slideLayouts/slideLayout1.xml'
    assert {(owner,kind,target) for (owner,_),(kind,target) in links.items()} == {
        ('','officeDocument','ppt/presentation.xml'),('ppt/presentation.xml','slide',slide),
        ('ppt/presentation.xml','slideMaster',master),(master,'slideLayout',layout),
        (master,'theme','ppt/theme/theme1.xml'),(layout,'slideMaster',master),(slide,'slideLayout',layout)
    }
    pres = xml['ppt/presentation.xml']
    assert len(pres.findall('p:sldIdLst/p:sldId',ns))==1
    sid = pres.find('p:sldIdLst/p:sldId',ns).get(r+'id')
    assert links['ppt/presentation.xml',sid]==('slide',slide)
    dim=pres.find('p:sldSz',ns)
    W,H=int(dim.get('cx')),int(dim.get('cy'))
    assert (W,H)==(960*12700,540*12700)
    tree = xml[slide].find('p:cSld/p:spTree',ns)
    assert tree.find('.//p:pic',ns) is None
    ids,rects = {},{}
    for shape in tree.findall('p:sp',ns):
        nv = shape.find('p:nvSpPr/p:cNvPr',ns)
        key,id_=nv.get('name'),nv.get('id')
        assert key not in ids and id_ not in ids.values()
        assert shape.find('p:nvSpPr/p:cNvSpPr',ns).get('txBox')=='1'
        ids[key]=id_
        body = shape.find('p:txBody',ns)
        assert [t.text for t in body.findall('.//a:t',ns)] == [expected[key]]
        props=body.find('a:bodyPr',ns)
        assert props.find('a:noAutofit',ns) is not None and props.get('wrap')=='none'
        assert all(int(props.get(i+'Ins'))==101600 for i in 'lrtb')
        run=body.find('a:p/a:r/a:rPr',ns)
        assert run.find('a:latin',ns).get('typeface')=='Roboto'
        assert int(run.get('sz'))==(3600 if key=='review/title' else 2800)
        xf=shape.find('p:spPr/a:xfrm',ns)
        x,y,w,h=rects[key]=[int(xf.find('a:'+tag,ns).get(axis)) for tag,axis in [('off','x'),('off','y'),('ext','cx'),('ext','cy')]]
        assert 0<=x<x+w<=W and 0<=y<y+h<=H
        frame=next(n for n in frames if n['key']==key)
        assert frame['rect']==rects[key]
        m=frame['measured']
        assert m['requiredWidth']+203200<=w and m['requiredHeight']+203200<=h
        assert m['glyphs']>0 and m['ink'][0]>=-101600 and m['ink'][2]<=w-101600
    assert ids.keys()==expected.keys()
    for (x,y,w,h),(a,b,c,d) in combinations(rects.values(),2):
        assert x+w<=a or a+c<=x or y+h<=b or b+d<=y
    assert rects['review/revenue'][1]==rects['review/pipeline'][1]
    return parts,ids,rects,len(links)


summary={}
for target in ['native','wasm']:
    results=[]
    for i,version in enumerate(['base','edited']):
        outcome = proof[['base','good'][i]]
        assert outcome['value']['state']==states[i]
        path=f'{target}-{version}.pptx'
        parts,ids,rects,n=inspect(path,states[i],outcome['frames'])
        if target=='wasm': assert parts==native[i]
        results.append(parts)
        summary[path]=dict(sha256=sha(Path(path).read_bytes()),ids=ids,rects=rects,relationships=n,parts={k:sha(v) for k,v in parts.items()})
    a,b=results
    assert set(a)==set(b)
    changed=[p for p in a if a[p]!=b[p]]
    assert changed==[slide], changed
    assert a[slide].replace(states[0]['review/title'].encode(),states[1]['review/title'].encode(),1)==b[slide]
    if target=='native': native=results
detected=[]
for name,part,old,new in [
    ('flattened title',slide,b'<p:sp>',b'<p:pic>'),
    ('clipped title',slide,b'cx="10668000"',b'cx="2500000"'),
    ('broken layout link','ppt/slides/_rels/slide1.xml.rels',b'slideLayout1.xml',b'slideLayout9.xml')
]:
    stream=io.BytesIO()
    with zipfile.ZipFile(stream,'w') as z:
        for part_name,body in b.items():
            if part_name==part:
                assert old in body
                body=body.replace(old,new,1)
                if name=='flattened title':
                    body=body.replace(b'</p:sp>',b'</p:pic>',1)
            z.writestr(part_name,body)
    try:
        inspect(stream,states[1],proof['good']['frames'])
    except AssertionError:
        detected.append(name)
assert len(detected)==3
print(json.dumps({'packages':summary,'proof':proof,'negativeControls':detected},indent=2))
