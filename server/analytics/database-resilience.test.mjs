import test from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { attachPoolErrorHandler, runRetentionCleanup } from "./database-resilience.mjs";

test("idle database connection termination is handled without logging client secrets", () => {
  const pool = new EventEmitter(), records = [];
  attachPoolErrorHandler(pool, record => records.push(record));
  const error = Object.assign(new Error("private connection details"), { code: "57P01", client: { password: "secret" } });
  assert.doesNotThrow(() => pool.emit("error", error, { password: "secret" }));
  assert.doesNotThrow(() => pool.emit("error", Object.assign(new Error("private"), { code: "ECONNRESET" })));
  assert.deepEqual(records.map(JSON.parse), [
    { event: "database_pool_error", code: "57P01" },
    { event: "database_pool_error", code: "ECONNRESET" },
  ]);
  assert.ok(!records.join().includes("secret"));
  assert.ok(!records.join().includes("private"));
});

test("retention handles both sync and async failures and can run again after recovery", async () => {
  const calls = [], logs = [];
  let failed = true;
  const pool = { query(...args) {
    calls.push(args);
    if (failed && args[0].startsWith("delete from admin_sessions")) throw Object.assign(new Error("private"), { code: "57P01" });
    if (failed) return Promise.reject(Object.assign(new Error("secret connection"), { code: "ECONNRESET" }));
    return Promise.resolve({ rowCount: 0 });
  } };
  await runRetentionCleanup(pool, { geoRetentionDays: 180, retentionDays: 365 }, record => logs.push(JSON.parse(record)));
  assert.equal(calls.length, 4);
  assert.equal(logs.length, 4);
  assert.ok(logs.every(record => record.event === "database_retention_error"));
  failed = false;
  await runRetentionCleanup(pool, { geoRetentionDays: 180, retentionDays: 365 }, record => logs.push(JSON.parse(record)));
  assert.equal(calls.length, 8);
  assert.equal(logs.length, 4);
  assert.deepEqual(calls[2][1], [180]);
  assert.deepEqual(calls[3][1], [365]);
});
