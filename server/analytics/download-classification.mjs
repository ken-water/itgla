import { eventName } from "./lib.mjs";

// Reuse the ingestion classifier for history. Updates retain raw request data
// and fire the dirty-day trigger, so only affected daily facts are rebuilt.
export async function reclassifyDownloads(pool) {
  let cursor = "0";
  let changed = 0;
  while (true) {
    const { rows } = await pool.query(
      `select id,path,method,status_code,event_name from analytics_events
       where id > $1::bigint and path like '/downloads/%'
       order by id limit 500`, [cursor],
    );
    if (!rows.length) return changed;
    const ids = [];
    const names = [];
    for (const row of rows) {
      const name = eventName({ path: row.path, method: row.method, statusCode: row.status_code });
      if (name !== row.event_name) { ids.push(row.id); names.push(name); }
    }
    if (ids.length) {
      const result = await pool.query(
        `update analytics_events e set event_name=c.name
         from unnest($1::bigint[],$2::text[]) as c(id,name)
         where e.id=c.id and e.event_name is distinct from c.name`, [ids, names],
      );
      changed += result.rowCount;
    }
    cursor = String(rows.at(-1).id);
  }
}
