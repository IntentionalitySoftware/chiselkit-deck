from pathlib import Path
import json, hashlib, re

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

rows = {}
for target in ['native','wasm']:
    data = json.load(open(target+'.json'))
    features = {n['id']: n['features'] for n in data['resolve']['nodes']}
    for p in data['packages']:
        if p['name']=='deck-probe':
            continue
        label = p['name']+'-'+p['version']
        root = Path(p['manifest_path']).parent
        terms = {x.name:sha(x) for x in root.iterdir() if x.is_file() and re.match('^(LICENSE|COPYING|NOTICE|COPYRIGHT)',x.name,re.I)}
        if p['name']=='taffy':
            terms['upstream LICENSE']='f97daf1a0124413dccf399a4e6626b4b74acd05282f80b6d64ac82225650b77a'
        if p['name'].startswith(('oxml-','rpptx')):
            terms['upstream LICENSE']='758ff824fa4418fadbdd5be334b33a13fa82ae78488cc776234c31e58187ae52'
        declared=p['license']
        assert declared and not re.search('GPL|MPL|AGPL|SSPL|EUPL|CDDL|LicenseRef',declared)
        link=p['repository']
        row=rows.setdefault(label,{'license':declared,'repo':link,'notices':terms})
        row[target]=features[p['id']]
print(json.dumps(dict(sorted(rows.items())),separators=(',',':')))
