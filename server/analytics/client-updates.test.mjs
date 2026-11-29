import assert from "node:assert/strict";
import test from "node:test";
import { validateUpdateEvent, anonymousInstallation, saveUpdateEvent } from "./client-updates.mjs";

const event={event_id:'a'.repeat(32),installation_id:'b'.repeat(32),event:'upgraded',version:'0.7.0',from_version:'0.6.4',target_version:'0.7.0',platform:'windows',arch:'x86_64'};
test('update reports reject invented outcomes, downgrades and arbitrary private fields',()=>{
 assert.deepEqual(validateUpdateEvent(event),event);
 for(const patch of [{event:'installed'},{version:'0.6.4',target_version:'0.6.4'},{version:'0.5.0',target_version:'0.5.0'},{from_version:null},{asset:'secret'},{platform:'freebsd'},{event_id:'invalid'},{version:'1e2.0.0'},{version:123},{installation_id:['b'.repeat(32)]},{event_id:['a'.repeat(32)]}])assert.equal(validateUpdateEvent({...event,...patch}),null);
 assert.notEqual(anonymousInstallation(event.installation_id,'salt'),event.installation_id);
 assert.notEqual(anonymousInstallation(event.installation_id,'salt'),anonymousInstallation(event.installation_id,'other'));
});
test('update report storage uses idempotent keys and never persists the supplied installation ID',async()=>{
 const calls=[];const pool={query:async(sql,args)=>calls.push({sql,args})};
 assert.equal(await saveUpdateEvent(pool,event,'salt'),true);
 assert.match(calls[0].sql,/on conflict\(event_id\) do nothing/);
 assert.equal(calls[0].args.includes(event.installation_id),false);
 assert.equal(await saveUpdateEvent(pool,{...event,asset:'secret'},'salt'),false);
 assert.equal(calls.length,1);
});

test('in-client update stages require a target and stay distinct from successful upgrade',()=>{
 for(const name of ['download_started','download_verified','download_cancelled','download_failed','install_started']){
  const input={...event,event:name,version:'0.6.4',from_version:null,target_version:'0.6.5'};
  assert.deepEqual(validateUpdateEvent(input),input);
  assert.equal(validateUpdateEvent({...input,target_version:null}),null);
 }
});
