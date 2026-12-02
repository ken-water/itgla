// pg removes failed idle clients itself. Handle its pool event so a transient
// database restart does not become an uncaught Node error and terminate HTTP.
export function attachPoolErrorHandler(pool, log = console.error) {
  pool.on("error", (error) => reportDatabaseError("database_pool_error", error, log));
}

export function reportDatabaseError(event, error, log = console.error) {
  // Do not serialize the pg error/client: it can contain connection secrets,
  // query parameters and private infrastructure information.
  const code = typeof error?.code === "string" && /^[A-Z0-9_]{1,32}$/.test(error.code)
    ? error.code : "UNKNOWN";
  log(JSON.stringify({ event, code }));
}

export async function runRetentionCleanup(pool, config, log = console.error) {
  const queries = [
    ["delete from client_update_events where received_at < now()-interval '180 days'"],
    ["delete from admin_sessions where expires_at <= now()"],
    [`update analytics_events set
       ip_address=null, country_code=null, country_name=null, region=null, city=null,
       latitude=null, longitude=null, timezone=null, asn=null, organization=null, isp=null, geo_source=null
     where occurred_at < now() - ($1::int * interval '1 day')
       and (event_name='page_view' or left(event_name,9)='download_' or event_name='download')`, [config.geoRetentionDays]],
    ["delete from analytics_events where occurred_at < now() - ($1::int * interval '1 day')", [config.retentionDays]],
  ];
  // Await every rejection; fire-and-forget pg promises can also terminate Node.
  const outcomes = await Promise.allSettled(queries.map(args => Promise.resolve().then(() => pool.query(...args))));
  for (const outcome of outcomes) {
    if (outcome.status === "rejected") reportDatabaseError("database_retention_error", outcome.reason, log);
  }
}
