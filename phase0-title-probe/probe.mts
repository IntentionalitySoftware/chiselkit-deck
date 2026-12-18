import { readFileSync as read, writeFileSync as write } from 'node:fs'
import assert from 'node:assert/strict'
import { gzipSync, brotliCompressSync, constants } from 'node:zlib'
import { createHash } from 'node:crypto'
import { performance } from 'node:perf_hooks'

const start = process.memoryUsage()
const fixture = JSON.parse(read('fixture.json','utf8'))
const binary = read('target/wasm32-unknown-unknown/release/deck_probe.wasm')
const compileStart = performance.now()
const module = await WebAssembly.compile(binary)
const compileMs = performance.now() - compileStart
const imports = WebAssembly.Module.imports(module)
const stubs = {}
for (const {module: ns,kind,name} of imports) {
  assert.equal(kind,'function')
  ;(stubs[ns] ??= {})[name] = () => { throw Error(`Forbidden import ${ns}/${name}`) }
}
const instanceStart = performance.now()
const instance = await WebAssembly.instantiate(module,stubs)
const instanceMs = performance.now() - instanceStart
const { memory, buffer, batch } = instance.exports
const ptr = buffer()
const snapshots = []
function sample(name:string) {
  snapshots.push({name,linear:memory.buffer.byteLength,...process.memoryUsage()})
}
sample('instantiated')
const sizes = {}
function call(op:number, args:object, bytes = Buffer.alloc(0), name?:string) {
  const input = Buffer.from(JSON.stringify(args))
  assert(input.length+bytes.length <= 65536)
  const view = new Uint8Array(memory.buffer,ptr,65536)
  view.set(input)
  view.set(bytes,input.length)
  const len = batch(op,input.length,bytes.length)
  const result = Buffer.from(new Uint8Array(memory.buffer,ptr,len))
  if (name) {
    sizes[name] = {calls:1,jsonIn:input.length,binaryIn:bytes.length,out:len}
    sample(name)
  }
  return result
}
const {state,edits,reject,inputs} = fixture
const check = (s:string, e:object[]) => {
  const out = call(0,{state,edits:e,inputs},undefined,s)
  write(`wasm-${s}.json`,out)
  return JSON.parse(out)
}
const base = check('base',[])
const good = check('good',edits)
const bad = check('bad',reject)
assert(base.ok && good.ok && !bad.ok)
assert.equal(bad.code,'TextOverflow')
assert.equal(bad.details.key,'review/title')
assert(bad.details.widthDeficitEmu>0 && !('value' in bad))
assert.deepEqual(good.value.previous,[{key:'review/title',text:state['review/title']}])
const raw = call(1,{state},undefined,'create')
write('wasm-base.pptx',raw)
const edit = call(2,{edits,inputs},raw,'packageEdit')
write('wasm-edited.pptx',edit)
assert.deepEqual(JSON.parse(call(3,{},edit,'reopen')),good.value.state)
assert.deepEqual(JSON.parse(call(2,{edits:reject,inputs},raw,'refusePackage')),bad)
assert.deepEqual(call(2,{edits,inputs},raw),edit)
assert.deepEqual(call(1,{state}),raw)
const kit = {
  version:'phase0',
  checkpoint:(s:object)=>s,
  restore:(s:object)=>s,
  apply(state:object,edits:object[],inputs:{clockMs:number,seed:string,timeZone:string}) {
    const {frames,...outcome} = JSON.parse(call(0,{state,edits,inputs}))
    return outcome
  }
}
function bench(name:string,count:number, fn:()=>void) {
  for (let i=0;i<20;i++) fn()
  let timings=[]
  for (let i=0;i<count;i++) {
    const now=performance.now()
    fn()
    timings.push(performance.now()-now)
    if (i%10===0) sample(name)
  }
  timings.sort((a,b)=>a-b)
  return {count,medianMs:timings[Math.ceil(.50*count)-1],p95Ms:timings[Math.ceil(.95*count)-1],maxMs:timings.at(-1)}
}
const semantic = bench('semantic',500,()=>kit.apply(state,edits,inputs))
const packageEdit = bench('package',200,()=>call(2,{edits,inputs},raw))
sample('done')
const peak = Object.fromEntries(Object.keys(snapshots[0]).slice(1).map(k=>[k,Math.max(...snapshots.map(s=>s[k]))]))
const rssHighWaterKiB = process.resourceUsage().maxRSS
const result = {
  node:process.version,compileMs,instanceMs,imports,sizes,semantic,packageEdit,
  start,snapshots:snapshots.slice(0,8),peak,rssHighWaterKiB,
  wasm:{sha256:createHash('sha256').update(binary).digest('hex'),raw:binary.length,gzip9:gzipSync(binary,{level:9}).length,
    brotli6:brotliCompressSync(binary,{params:{[constants.BROTLI_PARAM_QUALITY]:6}}).length}
}
if (process.argv[2]) {
  const {jsonBackend} = await import(process.argv[2])
  const backend = jsonBackend(kit)
  assert.deepEqual(backend.apply(state,edits,inputs),{ok:true,value:{state:good.value.state,edits:good.value.changes,previous:good.value.previous}})
  assert.deepEqual(backend.apply(state,reject,inputs),bad)
  result.brain = 'jsonBackend success and refusal passed'
}
console.log(JSON.stringify(result,null,2))
