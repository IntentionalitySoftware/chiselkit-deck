type State = {layout:string, profile:string, text:Record<string,string>}
type Edit = {key:string, text:string}
type Inputs = {clockMs:number, seed:string, timeZone:string}
type Rect = [number,number,number,number]
type Run = {text:string, x:number, advance:number, glyphs:[number,number,number,Rect|null][]}
type Frame = {rect:Rect, pt:number, lines:{bounds:Rect, baseline:number, body:Run, marker:Run|null}[]}
type Snapshot = {text:string, frame:Frame}
type Change = {key:string, direct:boolean, before:Snapshot, after:Snapshot}
type Accepted = {ok:true, value:{state:State,changes:Change[],previous:Edit[]}}
type Refused = {ok:false, code:string, message:string, details?:Record<string,unknown>}
type Diagnostic = (Accepted & {scene:Record<string,Frame>,digest:string}) | (Refused & {proof?:unknown})

export function kit(call:(request:object)=>string) {
  function preview(state:State, edits:Edit[], inputs:Inputs):Diagnostic {
    return JSON.parse(call({state,edits,inputs}))
  }
  return {
    version:"review-1",
    checkpoint:(state:State)=>structuredClone(state),
    restore:(snapshot:State)=>structuredClone(snapshot),
    preview,
    apply(state:State, edits:Edit[], inputs:Inputs):Accepted|Refused {
      const outcome=preview(state,edits,inputs)
      if(outcome.ok) return {ok:true,value:outcome.value}
      const {proof,...result}=outcome
      return result
    }
  }
}
