import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs/promises";
import test from "node:test";
import pg from "pg";
import {saveUpdateEvent,updateSummary} from "./client-updates.mjs";

const connectionString=process.env.ITGLA_TEST_DATABASE_URL;
test("real database deduplicates retries and distinguishes page visits from new-version startup",{skip:!connectionString},async()=>{
 const namespace=`updates_test_${crypto.randomBytes(6).toString('hex')}`;
 const admin=new pg.Pool({connectionString});const pool=new pg.Pool({connectionString,options:`-c search_path=${namespace}`});
 try {
  await admin.query(`create schema ${namespace}`);
  await pool.query(await fs.readFile(new URL('schema.sql',import.meta.url),'utf8'));
  const event={event_id:'a'.repeat(32),installation_id:'b'.repeat(32),event:'download_page_opened',version:'0.6.4',from_version:null,target_version:'0.6.5',platform:'windows',arch:'x86_64'};
  await saveUpdateEvent(pool,event,'test-salt');await saveUpdateEvent(pool,event,'test-salt');
  let report=await updateSummary(pool,30);assert.equal(report.summary.length,1);assert.equal(report.summary[0].events,1);assert.equal(report.versions.length,0);
  await saveUpdateEvent(pool,{...event,event_id:'c'.repeat(32),event:'upgraded',from_version:'0.6.4',version:'0.6.5'},'test-salt');
  report=await updateSummary(pool,30);assert.equal(report.versions.length,1);assert.equal(report.versions[0].installations,1);assert.equal(report.versions[0].from_version,'0.6.4');assert.match(report.daily[0].day,/^\d{4}-\d{2}-\d{2}$/);
  const stored=(await pool.query('select installation_key from client_update_events')).rows;assert.ok(stored.every(row=>row.installation_key!==event.installation_id));
  assert.equal(await saveUpdateEvent(pool,{...event,event:'installed'},'test-salt'),false);
 }finally{await pool.end();await admin.query(`drop schema if exists ${namespace} cascade`);await admin.end();}
});
