import zipfile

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
with zipfile.ZipFile("seed.pptx", "w") as z:
    for path, body in sorted(parts.items()):
        z.writestr(zipfile.ZipInfo(path), body)
