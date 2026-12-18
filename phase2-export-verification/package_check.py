from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile
from xml.etree import ElementTree as ET
from copy import deepcopy
from itertools import combinations
import json,posixpath

assert __debug__
U=12700
out=Path("out")
trace=json.loads(Path("input/trace.json").read_text())
fixtures=json.loads(Path("input/fixtures.json").read_text())["cases"]
slides=["ppt/slides/slide1.xml","ppt/slides/slide2.xml"]
ns={"p":"http://schemas.openxmlformats.org/presentationml/2006/main",
    "a":"http://schemas.openxmlformats.org/drawingml/2006/main",
    "r":"http://schemas.openxmlformats.org/officeDocument/2006/relationships"}
def scene(variant,index):
    o=trace[index][0 if variant=="before" else 2]["out"]
    return {key:o["scene"][key] for key in fixtures[index]["state"]["text"]}

def read(file):
    with ZipFile(file) as z:
        assert z.testzip() is None and len(set(z.namelist()))==len(z.namelist())
        return {path:z.read(path) for path in z.namelist()}

def links(parts):
    docs={path:ET.fromstring(data) for path,data in parts.items()}
    types=docs["[Content_Types].xml"]
    overrides={e.get("PartName")[1:]:e.get("ContentType") for e in types if e.get("PartName")}
    assert set(overrides)==set(k for k in docs if k.endswith(".xml"))-{"[Content_Types].xml"}
    assert any(e.get("Extension")=="rels" and e.get("ContentType")=="application/vnd.openxmlformats-package.relationships+xml" for e in types)
    expected={"officeDocument":"presentationml.presentation.main","slideMaster":"presentationml.slideMaster","slideLayout":"presentationml.slideLayout","theme":"theme","slide":"presentationml.slide"}
    edges={}
    for part,root in docs.items():
        if not part.endswith(".rels"):continue
        folder,base=posixpath.split(part)
        owner=posixpath.join(posixpath.dirname(folder),base[:-5])
        assert owner=="" or owner in docs
        edges[owner]={}
        for rel in root:
            assert rel.get("TargetMode","Internal")=="Internal"
            kind=rel.get("Type").removeprefix(ns["r"]+"/")
            dest=posixpath.normpath(posixpath.join(posixpath.dirname(owner),rel.get("Target")))
            assert dest in docs and overrides[dest]=="application/vnd.openxmlformats-officedocument."+expected[kind]+"+xml","broken relationship"
            assert rel.get("Id") not in edges[owner]
            edges[owner][rel.get("Id")]=dest
    def walk(owner,visited):
        if owner in visited:return
        visited.add(owner)
        for dest in edges.get(owner,{}).values():walk(dest,visited)
    reached=set()
    walk("",reached)
    assert reached==set(overrides)|{""}
    for path in overrides:
        for e in docs[path].iter():
            for k,v in e.attrib.items():
                if k.startswith("{"+ns["r"]+"}"): assert v in edges[path]
    pres="ppt/presentation.xml"
    assert list(edges[""].values())==[pres]
    assert docs[pres].find("p:sldSz",ns).attrib=={"cx":str(960*U),"cy":str(540*U)}
    ids=docs[pres].findall("p:sldIdLst/p:sldId",ns)
    assert len({e.get("id") for e in ids})==2
    assert [edges[pres][e.get("{"+ns["r"]+"}id")] for e in ids]==slides
    for path in slides: assert list(edges[path].values())==["ppt/slideLayouts/slideLayout1.xml"]
    assert sum(map(len,edges.values()))==9
    return edges

def objects(data,expected,edit=None):
    root=ET.fromstring(data)
    shapes=root.findall("p:cSld/p:spTree/p:sp",ns)
    assert len(shapes)==len(expected) and not root.findall(".//p:pic",ns),"flattened"
    keys=[s.find("p:nvSpPr/p:cNvPr",ns).get("name") for s in shapes]
    assert keys==list(expected)
    ids=[e.get("id") for e in root.findall(".//p:cNvPr",ns)]
    assert len(set(ids))==len(ids)==len(keys)+1
    boxes={}
    for k,s in zip(keys,shapes):
        xfrm=s.find("p:spPr/a:xfrm",ns)
        l,t=[int(xfrm.find("a:off",ns).get(n)) for n in ("x","y")]
        w,h=[int(xfrm.find("a:ext",ns).get(n)) for n in ("cx","cy")]
        assert l>=0 and t>=0 and l+w<=960*U and t+h<=540*U
        boxes[k]=[l,t,l+w,t+h]
    for a,b in combinations(boxes.values(),2):
        assert a[2]<=b[0] or b[2]<=a[0] or a[3]<=b[1] or b[3]<=a[1],"overlap"
    lines=bullets=0
    for k,s in zip(keys,shapes):
        f=expected[k]
        assert s.find("p:nvSpPr/p:cNvSpPr",ns).get("txBox")=="1"
        assert s.find("p:spPr/a:prstGeom",ns).get("prst")=="rect"
        assert boxes[k]==f["rect"],"clipped or displaced"
        body=s.find("p:txBody",ns)
        settings=body.find("a:bodyPr",ns)
        assert settings.attrib==dict(wrap="none",lIns="50800",tIns="38100",rIns="38100",bIns="38100",anchor="t")
        assert len(settings)==1 and settings.find("a:noAutofit",ns) is not None
        p,=body.findall("a:p",ns)
        props=p.find("a:pPr",ns)
        marker=f["lines"][0]["marker"]
        if marker:
            assert props.find("a:buChar",ns).get("char")=="•" and props.find("a:buFont",ns).get("typeface")=="Roboto"
            assert props.find("a:buSzPct",ns).get("val")=="100000"
            bullets+=1
        else:assert props.find("a:buNone",ns) is not None
        indent=24*U if marker else 0
        assert props.attrib==dict(marL=str(indent),indent=str(-indent),algn="l")
        for kind in ("spcBef","spcAft"):assert props.find(f"a:{kind}/a:spcPts",ns).get("val")=="0"
        assert 127*int(props.find("a:lnSpc/a:spcPts",ns).get("val"))==f["lines"][0]["bounds"][3]-f["lines"][0]["bounds"][1]
        texts=[r["body"]["text"] for r in f["lines"]]
        if edit and k==edit[0]:texts=[edit[1]]
        assert [e.tag.split("}")[1] for e in p]==["pPr","r"]+["br","r"]*(len(texts)-1),"break loss"
        assert [e.text for e in p.findall("a:r/a:t",ns)]==texts,"word loss"
        for child in list(p)[1:]:
            style=child.find("a:rPr",ns)
            assert style.find("a:latin",ns).get("typeface")=="Roboto"
            assert int(style.get("sz"))==f["pt"]*100 and style.get("b")==style.get("i")=="0"
        lines+=len(texts)
    assert bullets==4
    return dict(objects=len(keys),paragraphs=len(keys),lines=lines,bullets=bullets,ids=dict(zip(keys,ids[1:])))

def resave(src,key,text):
    for prefix,url in ns.items():ET.register_namespace(prefix,url)
    count=0
    with ZipFile(out/"resaved.pptx","w") as z:
        for path,data in src.items():
            if path in slides:
                root=ET.fromstring(data)
                for s in root.findall(".//p:sp",ns):
                    if s.find("p:nvSpPr/p:cNvPr",ns).get("name")!=key:continue
                    run,=s.findall("p:txBody/a:p/a:r/a:t",ns)
                    run.text=text
                    count+=1
                    data=ET.tostring(root,encoding="utf-8")
            z.writestr(path,data)
    assert count==1
    return read(out/"resaved.pptx")

def controls(parts,i):
    detected=[]
    path=slides[i]
    expected=scene("edited",i)
    for label in ("flattened","clipped","overlap","word loss","break loss","broken relationship"):
        root=ET.fromstring(parts[path])
        shapes=root.findall(".//p:sp",ns)
        last=shapes[-1]
        if label=="flattened":shapes[0].tag="{"+ns["p"]+"}pic"
        if label=="clipped":last.find(".//a:ext",ns).set("cy","10000")
        if label=="overlap":last.find(".//a:off",ns).set("y",shapes[-2].find(".//a:off",ns).get("y"))
        if label=="word loss":last.find(".//a:t",ns).text="Lost"
        if label=="break loss":
            p=last.find(".//a:p",ns)
            p.remove(p.find("a:br",ns))
        try:
            if label=="broken relationship":
                name=f"ppt/slides/_rels/slide{i+1}.xml.rels"
                links({**parts,name:parts[name].replace(b"slideLayout1.xml",b"missing.xml")})
            else:objects(ET.tostring(root),expected)
        except AssertionError as err:
            assert label in str(err),(label,err)
            detected.append(label)
        else:raise AssertionError(label+" escaped")
    return detected

if __name__=="__main__":
    result={}
    edit=("revenue/value","$13.1M")
    before=read(out/"before.pptx")
    edited=read(out/"edited.pptx")
    saved=resave(edited,*edit)
    for version,parts in (("before",before),("edited",edited),("resaved",saved)):
        edges=links(parts)
        summary=[objects(parts[path],scene(version,i),edit if version=="resaved" else None) for i,path in enumerate(slides)]
        result[version]=dict(summary=summary,parts={k:sha256(v).hexdigest() for k,v in parts.items()})
        if version=="before":result["links"]=edges
        else:
            assert result["links"]==edges
            assert [e["ids"] for e in summary]==[e["ids"] for e in result["before"]["summary"]]
    assert set(before)==set(edited)==set(saved)
    assert {p for p in edited if before[p]!=edited[p]}==set(slides)
    assert [p for p in saved if saved[p]!=edited[p]]==[slides[0]]
    assert ET.canonicalize(saved[slides[0]])==ET.canonicalize(edited[slides[0]].replace(b"$12.9M",b"$13.1M"))
    result["change"]=dict(edit=edit,unchangedParts=len(saved)-1,canonicalXmlOnlyValueChanged=True)
    result["detected"]=[controls(edited,i) for i in (0,1)]
    print(json.dumps(result,indent=2))
