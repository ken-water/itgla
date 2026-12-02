import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import pg from "pg";
import { attachPoolErrorHandler } from "./database-resilience.mjs";

const connectionString = process.env.ITGLA_TEST_DATABASE_URL;
test("real pg pool recovers after its own idle backend is terminated", { skip: !connectionString, timeout: 10000 }, async () => {
  const records = [];
  const pool = new pg.Pool({ connectionString, max: 1 });
  const control = new pg.Pool({ connectionString, max: 1 });
  attachPoolErrorHandler(pool, value => records.push(JSON.parse(value)));
  try {
    const client = await pool.connect();
    const { rows } = await client.query("select pg_backend_pid() as pid");
    const pid = rows[0].pid;
    client.release();
    // Kill only this test's idle connection, never the PostgreSQL service or
    // a production application backend. The controller uses another pool.
    const failed = once(pool, "error");
    const result = await control.query("select pg_terminate_backend($1) as terminated", [pid]);
    assert.equal(result.rows[0].terminated, true);
    await failed;
    assert.deepEqual(records, [{ event: "database_pool_error", code: "57P01" }]);
    const recovered = await pool.query("select pg_backend_pid() as pid, 1 as healthy");
    assert.equal(recovered.rows[0].healthy, 1);
    assert.notEqual(recovered.rows[0].pid, pid);
  } finally {
    await Promise.all([pool.end(), control.end()]);
  }
});
