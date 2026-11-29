import crypto from "node:crypto";

const version = /^(?:0|[1-9]\d{0,8})\.(?:0|[1-9]\d{0,8})\.(?:0|[1-9]\d{0,8})$/;
const id = /^[a-f0-9]{32}$/;
const names = new Set(["check", "offered", "download_page_opened", "download_started", "download_verified", "download_cancelled", "download_failed", "install_started", "upgraded"]);

export function validateUpdateEvent(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const fields = ["event_id", "installation_id", "event", "version", "from_version", "target_version", "platform", "arch"];
  if (Object.keys(value).length !== fields.length || fields.some(key => !Object.hasOwn(value,key))) return null;
  if (["event_id","installation_id","event","version","platform","arch"].some(key => typeof value[key] !== "string")) return null;
  if (!id.test(value.event_id) || !id.test(value.installation_id) || !names.has(value.event) || !version.test(value.version)) return null;
  if (!["windows","linux","macos"].includes(value.platform) || !["x86_64","aarch64"].includes(value.arch)) return null;
  if ([value.from_version,value.target_version].some(v => v !== null && (typeof v !== "string" || !version.test(v)))) return null;
  if (value.event === "upgraded") {
    if (!value.from_version || value.target_version !== value.version) return null;
    const a=value.version.split('.').map(Number), b=value.from_version.split('.').map(Number);
    const first=a.findIndex((v,i)=>v!==b[i]);
    if (first<0 || a[first]<=b[first]) return null;
  }
  if (["offered","download_page_opened","download_started","download_verified","download_cancelled","download_failed","install_started"].includes(value.event) && !value.target_version) return null;
  return value;
}

export function anonymousInstallation(value, salt) {
  return crypto.createHmac("sha256",salt).update(`updates:${value}`).digest("hex");
}

export async function saveUpdateEvent(pool, payload, salt) {
  const event=validateUpdateEvent(payload);
  if (!event) return false;
  await pool.query(`insert into client_update_events(event_id,installation_key,event_name,version,from_version,target_version,platform,arch)
    values($1,$2,$3,$4,$5,$6,$7,$8) on conflict(event_id) do nothing`,
  [event.event_id,anonymousInstallation(event.installation_id,salt),event.event,event.version,event.from_version,event.target_version,event.platform,event.arch]);
  return true;
}

export async function updateSummary(pool, days) {
  const [summary,versions,daily]=await Promise.all([
    pool.query(`select event_name,count(*)::int as events,count(distinct installation_key)::int as installations from client_update_events where received_at>=now()-($1::int*interval '1 day') group by event_name order by event_name`,[days]),
    pool.query(`select from_version,target_version,platform,arch,count(distinct installation_key)::int as installations from client_update_events where event_name='upgraded' and received_at>=now()-($1::int*interval '1 day') group by 1,2,3,4 order by installations desc limit 100`,[days]),
    pool.query(`select to_char(received_at at time zone 'UTC','YYYY-MM-DD') as day,event_name,count(*)::int as events from client_update_events where received_at>=now()-($1::int*interval '1 day') group by 1,2 order by 1,2`,[days]),
  ]);
  return {days,summary:summary.rows,versions:versions.rows,daily:daily.rows,scope:"Optional anonymous client reports; upgraded means a newer client reported its first startup, not a verified installation. Dates use UTC receipt time. No baseline exists for pre-feature clients."};
}
