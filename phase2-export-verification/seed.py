import json
from pathlib import Path
from hashlib import sha256
import os
import sys

p = "http://schemas.openxmlformats.org/presentationml/2006/main"
a = "http://schemas.openxmlformats.org/drawingml/2006/main"
r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
ns = f'xmlns:p="{p}" xmlns:a="{a}" xmlns:r="{r}"'
parts = {}


def relations(path, *pairs):
    body = "".join(f'<Relationship Id="rId{i}" Type="{r}/{kind}" Target="{target}"/>' for i, (kind, target) in enumerate(pairs, 1))
    parts[path] = f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>'


relations("_rels/.rels", ("officeDocument","ppt/presentation.xml"))
relations("ppt/_rels/presentation.xml.rels", ("slideMaster","slideMasters/slideMaster1.xml"))
relations("ppt/slideMasters/_rels/slideMaster1.xml.rels", ("slideLayout","../slideLayouts/slideLayout1.xml"), ("theme","../theme/theme1.xml"))
relations("ppt/slideLayouts/_rels/slideLayout1.xml.rels", ("slideMaster","../slideMasters/slideMaster1.xml"))
parts["ppt/presentation.xml"] = f'''<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst/><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>'''
tree = '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>'
colors = ["dk1","lt1","dk2","lt2",*[f"accent{i}" for i in range(1,7)],"hlink","folHlink"]
palette = ["162942","FFFFFF","204064","F6F9FC","147367","1653A2","7A52A7","CC6655","D3A04A","3E8795","2136C0","6D259B"]
mapping = " ".join(f'{alias}="{color}"' for alias,color in zip(["tx1","bg1","tx2","bg2",*colors[4:]],colors))
parts["ppt/slideMasters/slideMaster1.xml"] = f'''<p:sldMaster {ns}>{tree}<p:clrMap {mapping}/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle/></p:txStyles></p:sldMaster>'''
parts["ppt/slideLayouts/slideLayout1.xml"] = f'''<p:sldLayout {ns} type="blank" preserve="1">{tree}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>'''
scheme = "".join(f'<a:{key}><a:srgbClr val="{value}"/></a:{key}>' for key,value in zip(colors,palette))
fonts = "".join(f'<a:{name}Font><a:latin typeface="Roboto"/><a:ea typeface=""/><a:cs typeface=""/></a:{name}Font>' for name in ["major","minor"])
fill = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
line = f'<a:ln w="12700">{fill}</a:ln>'
effect = '<a:effectStyle><a:effectLst/></a:effectStyle>'
parts["ppt/theme/theme1.xml"] = f'''<a:theme xmlns:a="{a}" name="Review"><a:themeElements><a:clrScheme name="Review">{scheme}</a:clrScheme><a:fontScheme name="Review">{fonts}</a:fontScheme><a:fmtScheme name="Review"><a:fillStyleLst>{fill*3}</a:fillStyleLst><a:lnStyleLst>{line*3}</a:lnStyleLst><a:effectStyleLst>{effect*3}</a:effectStyleLst><a:bgFillStyleLst>{fill*3}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>'''
overrides = "".join(f'<Override PartName="/{path}" ContentType="application/vnd.openxmlformats-officedocument.{kind}+xml"/>' for path,kind in zip([k for k in parts if k.endswith(".xml")],["presentationml.presentation.main","presentationml.slideMaster","presentationml.slideLayout","theme"]))
parts["[Content_Types].xml"] = f'''<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>'''
relations("ppt/_rels/presentation.xml.rels", ("slideMaster","slideMasters/slideMaster1.xml"),("slide","slides/slide1.xml"),("slide","slides/slide2.xml"))
parts["ppt/presentation.xml"]=parts["ppt/presentation.xml"].replace('<p:sldIdLst/>','<p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId3"/></p:sldIdLst>')
for index in (1,2):
    relations(f"ppt/slides/_rels/slide{index}.xml.rels",("slideLayout","../slideLayouts/slideLayout1.xml"))
    extra=f'<Override PartName="/ppt/slides/slide{index}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>'
    parts["[Content_Types].xml"]=parts["[Content_Types].xml"].replace("</Types>",extra+"</Types>")

for entry in Path("locked.sha256").read_text().splitlines():
    digest,path=entry.split()
    assert sha256(Path(path).read_bytes()).hexdigest()==digest
sys.path.insert(0,str(Path("input").resolve()))
os.chdir("input")
import font
trace=json.loads(Path("trace.json").read_text())
tests=json.loads(Path("fixtures.json").read_text())["cases"]
evidence=json.loads(Path("evidence.json").read_text())
string=lambda s:json.dumps(s,ensure_ascii=False)
print(f"const NS:&str={string(ns)};")
print("const STATIC:&[(&str,&str)]=&[")
for path,xml in sorted(parts.items()):
    print(f"({string(path)},{string(xml)}),")
print("];")
used={}
for i,version in enumerate(["BEFORE","EDITED"]):
    print(f"const {version}:Deck=[")
    for t,steps in zip(tests,trace):
        out=steps[2*i]["out"]
        scene=out["scene"]
        digest=sha256(json.dumps(scene,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
        assert digest==evidence[t["state"]["layout"]]["sceneDigests"][i]
        print("&[")
        for key in t["state"]["text"]:
            frame=scene[key]
            rect=frame["rect"]
            print(f'Slot{{key:"{key}",rect:{rect},pt:{frame["pt"]},rows:&[')
            for line in frame["lines"]:
                print(f'Row{{text:{string(line["body"]["text"])},bullet:{str(bool(line["marker"])).lower()},base:{line["baseline"]},glyphs:&[')
                for run in (line["marker"],line["body"]):
                    if not run: continue
                    text=run["text"]
                    for gid,x,y,box in run["glyphs"]:
                        s="fi" if gid==1834 else text[0]
                        assert text.startswith(s) and font.shape(s)==[gid] and y==line["baseline"]
                        text=text[len(s):]
                        width=font.u(font.tables["hmtx"]+min(gid,font.u(font.tables["hhea"]+34)-1)*4)
                        assert used.setdefault(gid,(s,width))==(s,width)
                        print(f"({gid},{x}),",end="")
                    assert not text
                print("]},")
            print("]},")
        print("],")
    print("];")
print('const MAP:&[(u16,&str,i32)]=&[')
for gid,(s,width) in sorted(used.items()):
    print(f'({gid},"{s.encode("utf-16-be").hex().upper()}",{width}),')
print('];')
