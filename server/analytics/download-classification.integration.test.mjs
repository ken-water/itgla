import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs/promises";
import test from "node:test";
import { reclassifyDownloads } from "./download-classification.mjs";

const connectionString = process.env.ITGLA_TEST_DATABASE_URL;
test("historical classification preserves requests, invalidates old facts and is idempotent", { skip: !connectionString }, async () => {
  const { Pool } = await import("pg");
  const namespace = `itgla_test_download_${crypto.randomBytes(6).toString("hex")}`;
  const admin = new Pool({ connectionString, max: 1 });
  const pool = new Pool({ connectionString, options: `-c search_path=${namespace},public` });
  try {
    await admin.query(`create schema ${namespace}`);
    await pool.query(await fs.readFile(new URL("schema.sql", import.meta.url), "utf8"));
    await pool.query(await fs.readFile(new URL("rollups.sql", import.meta.url), "utf8"));
    const packagePath = "/downloads/v0.6.4/itgla-v0.6.4-linux-x86_64.deb";
    const cases = [
      ["/downloads/.env", "GET", 404, "download_failure", "download_probe"],
      [packagePath, "HEAD", 200, "download_success", "download_metadata"],
      [packagePath, "GET", 206, "download_success", "download_partial"],
      [packagePath, "GET", 499, "download_failure", "download_cancelled"],
      ["/downloads/v0.6.4/sha256sums", "GET", 404, "download_failure", "download_checksum_failure"],
      [packagePath, "GET", 502, "download_failure", "download_failure"],
      [packagePath, "GET", 200, "download_success", "download_success"],
    ];
    for (const [index, [path, method, status, old]] of cases.entries()) {
      await pool.query(`insert into analytics_events(event_key,event_name,path,method,status_code,bytes_sent,visitor_key,user_agent,occurred_at)
        values($1,$2,$3,$4,$5,123,'anonymous','Example Browser',now()-interval '3 days')`, [String(index), old, path, method, status]);
    }
    const before = (await pool.query("select id,event_key,path,method,status_code,bytes_sent,visitor_key,occurred_at from analytics_events order by id")).rows;
    await pool.query("delete from analytics_dirty_days");
    assert.equal(await reclassifyDownloads(pool), 5);
    assert.deepEqual((await pool.query("select event_name from analytics_events order by id")).rows.map(row => row.event_name), cases.map(row => row[4]));
    assert.deepEqual((await pool.query("select id,event_key,path,method,status_code,bytes_sent,visitor_key,occurred_at from analytics_events order by id")).rows, before);
    assert.equal((await pool.query("select count(*)::int n from analytics_dirty_days")).rows[0].n, 1);
    await pool.query("delete from analytics_dirty_days");
    assert.equal(await reclassifyDownloads(pool), 0);
    assert.equal((await pool.query("select count(*)::int n from analytics_dirty_days")).rows[0].n, 0);
    // Cover a second batch and bigint IDs without changing unrelated requests.
    await pool.query(`insert into analytics_events(id,event_key,event_name,path,method,status_code,visitor_key,occurred_at)
      select 9007199254741000::bigint+n,'batch-'||n,'download_failure','/downloads/scan-'||n,'GET',404,'anonymous',now()-interval '3 days'
      from generate_series(1,501) n`);
    assert.equal(await reclassifyDownloads(pool), 501);
    assert.equal((await pool.query("select count(*)::int n from analytics_events where event_name='download_probe'")).rows[0].n, 502);
    assert.equal(await reclassifyDownloads(pool), 0);
  } finally {
    await pool.end();
    await admin.query(`drop schema if exists ${namespace} cascade`);
    await admin.end();
  }
});
