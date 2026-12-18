import { createConverter } from '@matbee/libreoffice-converter/server';
import wasmLoader from '@matbee/libreoffice-converter/wasm/loader';
import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const filename='Roboto-Regular.ttf';
const local=path=>new URL('../'+path,import.meta.url);
const data=readFileSync(local('input/'+filename));
const lo=await createConverter({includeSystemFonts:false,fonts:[{filename,data}],wasmLoader});
try {
  const kit=lo.lokBindings, fs=lo.module.FS;
  console.log(kit.getVersionInfo(),process.version,Intl.DateTimeFormat().resolvedOptions().locale);
  const fonts='/instdir/share/fonts/truetype/';
  console.log('Roboto candidates',fs.readdir(fonts).filter(s=>s.toLowerCase().includes('roboto')));
  assert(data.equals(fs.readFile(fonts+filename)));
  for(const name of process.argv.slice(2)){
    const path='/tmp/'+name;
    fs.writeFile(path+'.pptx',readFileSync(local(`out/${name}.pptx`)));
    const doc=kit.documentLoad(path+'.pptx');
    assert(doc);
    try {
      const type=kit.documentGetDocumentType(doc),slides=kit.documentGetParts(doc);
      console.log(name,{type,slides});
      assert.equal(type,2);
      assert.equal(slides,2);
      kit.documentSaveAs(doc,path+'.pdf','pdf');
      writeFileSync(local(`${process.env.DEST}/${name}-impress.pdf`),fs.readFile(path+'.pdf'));
    } finally { kit.documentDestroy(doc); }
  }
} finally {await lo.destroy();}
process.exit(0);
