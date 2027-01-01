// Use the package path, never the browser OS: users can download for another host.
export const downloadDimensionsSql = `case
  when path ~* '-windows-' then 'Windows'
  when path ~* '-macos-' then 'macOS'
  when path ~* '-linux-' then 'Linux'
  else 'Unknown' end as platform,
  case when path ~* '-(arm64|aarch64)[.-]' then 'ARM64'
    when path ~* '-x86_64[.-]' then 'x86_64' else 'Unknown' end as architecture,
  case when path ~* '[.]tar[.]gz$' then 'tar.gz'
    else lower(substring(path from '[.]([^.]+)$')) end as format`;

export async function downloadPlatforms(pool, days) {
  const { rows } = await pool.query(`with packages as (
    select *, ${downloadDimensionsSql} from itgla_report_events($1)
    where occurred_at >= now() - ($1::int * interval '1 day')
      and visitor_quality='meaningful'
      and event_name in ('download_success','download','download_failure','download_partial','download_cancelled')
      and path ~* '^/downloads/.*[.](exe|msi|zip|dmg|deb|rpm|appimage|tar[.]gz)$'
  ) select to_char(occurred_at at time zone 'UTC','YYYY-MM-DD') as day,
    platform,architecture,format,
    coalesce(sum(event_count) filter(where event_name in ('download_success','download')),0)::int as downloads,
    coalesce(sum(event_count) filter(where event_name='download_failure'),0)::int as failures,
    coalesce(sum(event_count) filter(where event_name='download_partial'),0)::int as partials,
    coalesce(sum(event_count) filter(where event_name='download_cancelled'),0)::int as cancelled
    from packages group by 1,2,3,4 order by 1,2,3,4`, [days]);
  const groups = new Map();
  for (const row of rows) {
    const key = JSON.stringify([row.platform, row.architecture, row.format]);
    const total = groups.get(key) || { platform: row.platform, architecture: row.architecture, format: row.format, downloads: 0, failures: 0, partials: 0, cancelled: 0 };
    for (const metric of ['downloads','failures','partials','cancelled']) total[metric] += Number(row[metric]);
    groups.set(key, total);
  }
  return { summary: [...groups.values()], daily: rows };
}
