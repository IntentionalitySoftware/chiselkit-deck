import assert from 'node:assert/strict'
import {readFileSync,writeFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {kit} from './kit.mts'

const fixture=JSON.parse(readFileSync('fixtures.json','utf8'))
const {inputs}=fixture
const wasm=await WebAssembly.compile(readFileSync('target/wasm32-unknown-unknown/release/deck_fit.wasm'))
assert.deepEqual(WebAssembly.Module.imports(wasm),[])
let first:string[]=[]
const hashes:Record<string,string[]>={}
for(const mode of ['native','wasm','native-repeat','wasm-repeat']){
  const {memory,buffer,batch}=(await WebAssembly.instantiate(wasm,{})).exports as {
    memory:WebAssembly.Memory,buffer:()=>number,batch:(n:number)=>number
  }
  const ptr=buffer()
  const raw:string[]=[]
  const api=kit((req)=>{
    const data=Buffer.from(JSON.stringify(req))
    let response:string
    if(mode.startsWith('native')){
      response=execFileSync('target/release/deck-fit',{input:data,encoding:'utf8'})
    }else{
      assert(data.length<=524288)
      new Uint8Array(memory.buffer,ptr,data.length).set(data)
      const len=batch(data.length)
      response=Buffer.from(memory.buffer,ptr,len).toString()
    }
    if(first.length) assert(response===first[raw.length],`${mode} mismatch at ${raw.length}`)
    raw.push(response)
    return response
  })
  const trace=fixture.cases.map(({state,fit,over,wide})=>{
    let head=api.restore(JSON.parse(JSON.stringify(api.checkpoint(state))))
    let tx=0
    const steps=[]
    function step(name,edits,write=false){
      const original=structuredClone(head)
      const out=api.preview(head,edits,inputs)
      if(write){
        const applied=api.apply(head,edits,inputs)
        const {proof,scene,digest,...expected}=out
        assert.deepEqual(applied,expected)
        assert.deepEqual(head,original)
        if(applied.ok){head=applied.value.state;tx++}
      }
      steps.push({name,edits,tx,out})
      return out
    }
    const base=step("base",[])
    assert(base.ok)
    const preview=step("preview",fit)
    const commit=step("commit",fit,true)
    assert.deepEqual(preview,commit)
    assert(commit.ok)
    assert(step("prefix",over.slice(0,1)).ok)
    assert(!step("over",over,true).ok)
    assert(!step("wide",wide,true).ok)
    const current=step("head",[])
    assert.deepEqual(current.scene,commit.scene)
    const undo=step("undo",commit.value.previous,true)
    assert.deepEqual(undo.scene,base.scene)
    assert.deepEqual(head,state)
    assert.equal(undo.digest,base.digest)
    assert.equal(tx,2)
    return steps
  })
  if(mode==='native'){
    first=raw
    writeFileSync('trace.json',JSON.stringify(trace))
  }
  assert.equal(raw.length,first.length)
  hashes[mode]=raw.map(s=>createHash('sha256').update(s).digest('hex'))
  console.log(mode,raw.length,'calls; max reply',Math.max(...raw.map(s=>Buffer.byteLength(s))),'bytes')
}
writeFileSync('parity.json',JSON.stringify(hashes,null,2))
console.log('No WASM imports. All calls byte-identical across four passes.')
