import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import test from 'node:test';
import { downloadPlatforms } from './download-platforms.mjs';

const connectionString = process.env.ITGLA_TEST_DATABASE_URL;
test('package platforms preserve architecture, formats and request outcomes', { skip: !connectionString }, async () => {
  const { Pool } = await import('pg');
  const namespace = 'itgla_platform_test_' + crypto.randomBytes(6).toString('hex');
  const pool = new Pool({connectionString, max:1});
  try {
    await pool.query(`create schema ${namespace}`);
    await pool.query(`set search_path=${namespace},public`);
    await pool.query(`create table events (path text,event_name text,event_count int,visitor_quality text,occurred_at timestamptz)`);
    await pool.query(`create function itgla_report_events(integer) returns setof events language sql as 'select * from events'`);
    const cases = [
      ['windows-x86_64-setup.exe','download_success',5],
      ['windows-x86_64.zip','download_success',2],
      ['macos-arm64.dmg','download_success',3],
      ['macos-x86_64.dmg','download_success',4],
      ['linux-x86_64.deb','download_success',6],
      ['linux-x86_64.rpm','download_failure',1],
      ['linux-x86_64.AppImage','download_partial',8],
      ['macos-arm64.dmg','download_cancelled',1],
      ['windows-x86_64-setup.exe','download_metadata',100],
      ['macos-arm64.dmg.sha256','download_success',100],
    ];
    for (const [suffix,event,count] of cases) await pool.query(`insert into events values($1,$2,$3,'meaningful',now())`, ['/downloads/v0.6.7/itgla-v0.6.7-'+suffix,event,count]);
    await pool.query(`insert into events values('/downloads/v0.6.7/itgla-v0.6.7-linux-x86_64.deb','download_success',100,'probe',now())`);
    const result = await downloadPlatforms(pool,30);
    assert.equal(result.summary.reduce((sum,row)=>sum+row.downloads,0),20);
    assert.equal(result.summary.find(row=>row.platform==='macOS'&&row.architecture==='ARM64').downloads,3);
    assert.equal(result.summary.find(row=>row.platform==='macOS'&&row.architecture==='ARM64').cancelled,1);
    assert.equal(result.summary.find(row=>row.format==='appimage').partials,8);
    assert.equal(result.summary.find(row=>row.format==='rpm').failures,1);
    assert.equal(result.summary.length,7);
    assert.ok(result.daily.every(row=>/^\d{4}-\d{2}-\d{2}$/.test(row.day)));
  } finally {
    await pool.query(`drop schema if exists ${namespace} cascade`);
    await pool.end();
  }
});
