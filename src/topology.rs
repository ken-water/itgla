//! Saved-resource topology and the isolated, complete demonstration workspace.
use crate::{
    AppWindow, BusinessItem, TopologyEdge, TopologyNode,
    operational::Details,
    storage::{Repository, StorageError},
};
use rusqlite::params;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, VecDeque},
    rc::Rc,
};

const RELATIONS: [&str; 10] = [
    "owns",
    "contains",
    "resolves_to",
    "hosted_on",
    "origin_on",
    "depends_on",
    "replicates_to",
    "fails_over_to",
    "balances_to",
    "related_to",
];
const NODE_ROW_STEP: f32 = 108.0;
fn invalid(text: &str) -> StorageError {
    StorageError::InvalidImport(text.into())
}

fn view_key(kind: &str, id: i64) -> String {
    format!("{kind}:{id}")
}

fn view_keys(value: &str) -> BTreeSet<String> {
    value
        .lines()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

const MAP_PAGE_SIZE: usize = 80;
const MAP_CONTEXT_SIZE: usize = 80;
const MAP_EDGE_BUDGET: usize = 512;
const MAP_OVERVIEW_THRESHOLD: usize = 120;
const MAP_KINDS: [&str; 4] = ["business", "domain", "server", "service"];

/// Cycle-safe graph queries share one index instead of rescanning every edge per depth.
#[derive(Default)]
struct GraphIndex {
    neighbors: HashMap<String, Vec<String>>,
    children: HashMap<String, Vec<String>>,
    parents: HashMap<String, Vec<String>>,
}
impl GraphIndex {
    fn new(links: &[crate::relationships::ResourceLink]) -> Self {
        let mut index = Self::default();
        for link in links {
            let source = view_key(&link.source_type, link.source_id);
            let target = view_key(&link.target_type, link.target_id);
            index
                .neighbors
                .entry(source.clone())
                .or_default()
                .push(target.clone());
            index
                .neighbors
                .entry(target.clone())
                .or_default()
                .push(source.clone());
            let pair = if link.relation_type == "hosted_on" {
                Some((target, source))
            } else if matches!(
                link.relation_type.as_str(),
                "owns" | "contains" | "resolves_to" | "origin_on"
            ) {
                Some((source, target))
            } else {
                None
            };
            if let Some((parent, child)) = pair {
                index
                    .children
                    .entry(parent.clone())
                    .or_default()
                    .push(child.clone());
                index.parents.entry(child).or_default().push(parent);
            }
        }
        for map in [
            &mut index.children,
            &mut index.parents,
            &mut index.neighbors,
        ] {
            for values in map.values_mut() {
                values.sort();
                values.dedup();
            }
        }
        index
    }

    fn walk(
        &self,
        seeds: &BTreeSet<String>,
        active: &BTreeSet<String>,
        upstream: bool,
    ) -> BTreeSet<String> {
        let map = if upstream {
            &self.parents
        } else {
            &self.children
        };
        let mut seen = seeds.clone();
        let mut queue: VecDeque<_> = seeds.iter().cloned().collect();
        while let Some(key) = queue.pop_front() {
            for next in map.get(&key).into_iter().flatten() {
                if active.contains(next) && seen.insert(next.clone()) {
                    queue.push_back(next.clone());
                }
            }
        }
        seen
    }
}

/// Visibility never writes to the repository. Ancestors keep focused paths meaningful.
fn indexed_subset(
    index: &GraphIndex,
    active: &BTreeSet<String>,
    focus: &str,
    hidden: &BTreeSet<String>,
    collapsed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut included = active.clone();
    if !focus.is_empty() {
        included.clear();
        for key in focus.lines().filter(|key| active.contains(*key)) {
            included.insert(key.to_owned());
            included.extend(
                index
                    .neighbors
                    .get(key)
                    .into_iter()
                    .flatten()
                    .filter(|key| active.contains(*key))
                    .cloned(),
            );
        }
        included = index.walk(&included, active, true);
    }
    let descendants = index.walk(collapsed, active, false);
    // A previously folded child must not float outside a newly folded ancestor.
    let mut roots: BTreeSet<_> = collapsed
        .iter()
        .filter(|key| {
            !index
                .parents
                .get(*key)
                .into_iter()
                .flatten()
                .any(|parent| descendants.contains(parent))
        })
        .cloned()
        .collect();
    if roots.is_empty()
        && let Some(root) = collapsed.first()
    {
        roots.insert(root.clone());
    }

    // Shared branches remain available through another uncollapsed parent.
    let shared: BTreeSet<_> = index
        .parents
        .iter()
        .filter(|(child, parents)| {
            descendants.contains(*child)
                && parents
                    .iter()
                    .any(|parent| active.contains(parent) && !descendants.contains(parent))
        })
        .map(|(child, _)| child.clone())
        .collect();
    let mut restored = shared.clone();
    let mut queue: VecDeque<_> = shared.into_iter().collect();
    while let Some(key) = queue.pop_front() {
        if collapsed.contains(&key) {
            continue;
        }
        for child in index.children.get(&key).into_iter().flatten() {
            if active.contains(child) && restored.insert(child.clone()) {
                queue.push_back(child.clone());
            }
        }
    }
    included.retain(|key| {
        active.contains(key)
            && !hidden.contains(key)
            && (!descendants.contains(key) || roots.contains(key) || restored.contains(key))
    });
    included
}

#[cfg(test)]
fn view_subset(
    active: &BTreeSet<String>,
    links: &[crate::relationships::ResourceLink],
    focus: &str,
    hidden: &BTreeSet<String>,
    collapsed: &BTreeSet<String>,
) -> BTreeSet<String> {
    indexed_subset(&GraphIndex::new(links), active, focus, hidden, collapsed)
}

#[derive(Clone)]
struct Resource {
    id: i64,
    kind: String,
    label: String,
    detail: String,
}
fn resources(repo: &Repository) -> Result<Vec<Resource>, StorageError> {
    let mut out = Vec::new();
    let entries = repo.inventory_entries()?;
    for b in repo.businesses()? {
        out.push(Resource {
            id: b.id,
            kind: "business".into(),
            label: b.name,
            detail: b.tags,
        });
    }
    for e in entries.iter().filter(|e| !e.hidden && e.kind == 1) {
        out.push(Resource {
            id: e.id,
            kind: "domain".into(),
            label: e.details.name.clone(),
            detail: if e.details.parent.is_empty() {
                e.details.cdn.clone()
            } else {
                format!("Subdomain of {}", e.details.parent)
            },
        });
    }
    for s in repo.display_server_records(false)? {
        out.push(Resource {
            id: s.id,
            kind: "server".into(),
            label: s.name,
            detail: s.ip_address,
        });
    }
    for e in entries.iter().filter(|e| !e.hidden && e.kind == 0) {
        out.push(Resource {
            id: e.id,
            kind: "service".into(),
            label: e.details.name.clone(),
            detail: format!("{} / {}", e.details.protocol, e.details.ports),
        });
    }
    // Parent domains precede children; services align with their hosting servers.
    let entries_by_id: HashMap<_, _> = entries.iter().map(|e| (e.id, e)).collect();
    let server_ids = out
        .iter()
        .filter(|r| r.kind == "server")
        .enumerate()
        .map(|(rank, r)| (r.id, rank))
        .collect::<HashMap<_, _>>();
    out.sort_by_cached_key(|r| {
        let entry = matches!(r.kind.as_str(), "domain" | "service")
            .then(|| entries_by_id.get(&r.id).copied())
            .flatten();
        let rank = match r.kind.as_str() {
            "business" => 0,
            "domain" => 1,
            "server" => 2,
            _ => 3,
        };
        let order = if r.kind == "service" {
            entry
                .and_then(|e| {
                    e.hosts
                        .iter()
                        .filter_map(|id| server_ids.get(id).copied())
                        .min()
                })
                .unwrap_or(usize::MAX)
        } else if r.kind == "domain" {
            usize::from(entry.is_some_and(|e| !e.details.parent.is_empty()))
        } else {
            0
        };
        (rank, order)
    });
    Ok(out)
}
fn key(kind: &str, id: i64) -> (String, i64) {
    (kind.into(), id)
}
fn relation_name(value: &str) -> String {
    value.replace('_', " ")
}

struct GraphSnapshot {
    revision: u64,
    data_version: i64,
    demo: bool,
    all: Vec<Resource>,
    links: Vec<crate::relationships::ResourceLink>,
    index: GraphIndex,
}
type GraphCache = RefCell<Option<Rc<GraphSnapshot>>>;
fn snapshot(
    w: &AppWindow,
    repo: &Repository,
    cache: &GraphCache,
) -> Result<Rc<GraphSnapshot>, StorageError> {
    let revision = repo.connection.total_changes();
    let data_version = repo
        .connection
        .query_row("PRAGMA data_version", [], |row| row.get(0))?;
    if let Some(saved) = cache.borrow().as_ref()
        && saved.revision == revision
        && saved.data_version == data_version
        && saved.demo == w.get_demo_mode()
    {
        return Ok(saved.clone());
    }
    let all = resources(repo)?;
    let links = repo.resource_links()?;
    let saved = Rc::new(GraphSnapshot {
        revision,
        data_version,
        demo: w.get_demo_mode(),
        index: GraphIndex::new(&links),
        all,
        links,
    });
    *cache.borrow_mut() = Some(saved.clone());
    Ok(saved)
}

pub fn refresh(w: &AppWindow, repo: &Repository) -> Result<(), StorageError> {
    refresh_cached(w, repo, &GraphCache::default())
}
fn refresh_cached(
    w: &AppWindow,
    repo: &Repository,
    cache: &GraphCache,
) -> Result<(), StorageError> {
    let data = snapshot(w, repo, cache)?;
    refresh_graph(w, repo, &data)
}
fn refresh_graph(
    w: &AppWindow,
    repo: &Repository,
    data: &GraphSnapshot,
) -> Result<(), StorageError> {
    let mut stmt=repo.connection.prepare("SELECT id,name,tags,notes FROM businesses WHERE (archived_at IS NOT NULL)=?1 ORDER BY lower(name),id LIMIT 1000")?;
    let contexts = repo.asset_contexts()?;
    let mut businesses = stmt
        .query_map([w.get_business_hidden()], |r| {
            Ok(BusinessItem {
                id: r.get::<_, i64>(0)? as i32,
                name: r.get::<_, String>(1)?.into(),
                tags: r.get::<_, String>(2)?.into(),
                notes: r.get::<_, String>(3)?.into(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let query = w.get_business_query().trim().to_lowercase();
    businesses.retain(|b| {
        query.is_empty()
            || format!(
                "{} {} {} {}",
                b.name,
                b.tags,
                b.notes,
                contexts
                    .get(&("business".to_owned(), i64::from(b.id)))
                    .map(|c| c.data.searchable())
                    .unwrap_or_default()
            )
            .to_lowercase()
            .contains(&query)
    });
    for business in &mut businesses {
        let context = contexts
            .get(&("business".to_owned(), i64::from(business.id)))
            .cloned()
            .unwrap_or_default();
        business.notes = format!("{} | {}", context.data.summary(), context.verification()).into();
    }
    w.set_business_grid(crate::tables::sorted(
        businesses
            .iter()
            .map(|b| {
                crate::tables::row(
                    b.id,
                    vec![b.name.to_string(), b.tags.to_string(), b.notes.to_string()],
                )
            })
            .collect(),
        w.get_business_grid_sort(),
    ));
    w.set_business_rows(ModelRc::new(VecModel::from(businesses)));
    let all = &data.all;
    w.set_topology_choices(ModelRc::new(VecModel::from(
        all.iter()
            .map(|r| format!("{}: {}", r.kind, r.label).into())
            .collect::<Vec<_>>(),
    )));
    let active_businesses = repo.businesses()?;
    let mut labels = vec!["All businesses".into()];
    labels.extend(active_businesses.iter().map(|b| b.name.clone().into()));
    if w.get_topology_filter() < 0 || w.get_topology_filter() as usize >= labels.len() {
        w.set_topology_filter(0);
    }
    w.set_topology_business_choices(ModelRc::new(VecModel::from(labels)));
    let links = &data.links;
    let index = &data.index;
    let active = all
        .iter()
        .map(|r| key(&r.kind, r.id))
        .collect::<BTreeSet<_>>();
    let mut included = active.clone();
    if w.get_topology_filter() > 0 {
        included.clear();
        if let Some(b) = active_businesses.get(w.get_topology_filter() as usize - 1) {
            included.insert(key("business", b.id));
        }
        let seeds = included
            .iter()
            .map(|(kind, id)| view_key(kind, *id))
            .collect();
        let keys = active
            .iter()
            .map(|(kind, id)| view_key(kind, *id))
            .collect();
        let downstream = index.walk(&seeds, &keys, false);
        included = active
            .iter()
            .filter(|(kind, id)| downstream.contains(&view_key(kind, *id)))
            .cloned()
            .collect();
    }
    let before_view = included.len();
    let hidden = view_keys(&w.get_topology_view_hidden());
    let collapsed = view_keys(&w.get_topology_view_collapsed());
    let active_view = included
        .iter()
        .map(|(kind, id)| view_key(kind, *id))
        .collect();
    let visible_view = indexed_subset(
        index,
        &active_view,
        format!(
            "{}\n{}",
            w.get_topology_view_focus(),
            w.get_topology_view_expanded()
        )
        .trim(),
        &hidden,
        &collapsed,
    );
    included.retain(|(kind, id)| visible_view.contains(&view_key(kind, *id)));
    w.set_topology_hidden_count((before_view - included.len()) as i32);
    let mut recovery_labels = Vec::new();
    let mut recovery_keys = Vec::new();
    for r in all {
        let k = view_key(&r.kind, r.id);
        if hidden.contains(&k) || collapsed.contains(&k) {
            recovery_labels.push(
                format!(
                    "{} {}: {}",
                    if hidden.contains(&k) {
                        "Show"
                    } else {
                        "Expand"
                    },
                    r.kind,
                    r.label
                )
                .into(),
            );
            recovery_keys.push(k.into());
        }
    }
    w.set_topology_recovery_choices(ModelRc::new(VecModel::from(recovery_labels)));
    w.set_topology_recovery_keys(ModelRc::new(VecModel::from(recovery_keys)));
    let total = included.len();
    let focus = w.get_topology_view_focus();
    let group = w.get_topology_group();
    let overview = total > MAP_OVERVIEW_THRESHOLD && focus.is_empty() && group.is_empty();
    w.set_topology_overview(overview);
    if overview {
        let nodes = MAP_KINDS
            .iter()
            .enumerate()
            .filter_map(|(lane, kind)| {
                let count = all
                    .iter()
                    .filter(|r| r.kind == *kind && included.contains(&key(&r.kind, r.id)))
                    .count();
                (count > 0).then(|| TopologyNode {
                    id: 0,
                    kind: (*kind).into(),
                    label: format!(
                        "{count} {}",
                        match *kind {
                            "business" => "businesses",
                            "domain" => "domains",
                            "server" => "servers",
                            _ => "services",
                        }
                    )
                    .into(),
                    detail: "Open this group to browse assets".into(),
                    px: 20.0 + lane as f32 * 300.0,
                    py: 48.0,
                    grouped: true,
                    child_count: count as i32,
                    collapsed: true,
                })
            })
            .collect::<Vec<_>>();
        w.set_topology_nodes(ModelRc::new(VecModel::from(nodes)));
        w.set_topology_edges(ModelRc::new(VecModel::from(Vec::<TopologyEdge>::new())));
        w.set_topology_height(180.0);
        w.set_topology_page(0);
        w.set_topology_page_count(1);
        w.set_topology_page_label(
            format!("{total} assets in this scope | Open a group or search any asset").into(),
        );
        refresh_search(w, all);
        w.set_topology_status("Group counts are an overview, not connection links. Choose a business above to narrow the scope.".into());
        return Ok(());
    }
    let mut candidates = all
        .iter()
        .filter(|r| {
            included.contains(&key(&r.kind, r.id))
                && (group.is_empty() || group == "all" || r.kind == group.as_str())
        })
        .collect::<Vec<_>>();
    if !focus.is_empty() {
        candidates.sort_by_key(|r| view_key(&r.kind, r.id) != focus.as_str());
    }
    let count = candidates.len();
    let pages = count.div_ceil(MAP_PAGE_SIZE).max(1);
    let page = (w.get_topology_page().max(0) as usize).min(pages - 1);
    let start = page * MAP_PAGE_SIZE;
    let primary: BTreeSet<_> = candidates
        .iter()
        .skip(start)
        .take(MAP_PAGE_SIZE)
        .map(|r| view_key(&r.kind, r.id))
        .collect();
    let ancestors = index.walk(&primary, &visible_view, true);
    let mut context: Vec<_> = all
        .iter()
        .filter(|r| {
            let k = view_key(&r.kind, r.id);
            ancestors.contains(&k) && !primary.contains(&k)
        })
        .collect();
    if !focus.is_empty() {
        let focus_path = index.walk(&view_keys(focus.as_str()), &visible_view, true);
        context
            .sort_by_key(|resource| !focus_path.contains(&view_key(&resource.kind, resource.id)));
    }
    let omitted = context.len().saturating_sub(MAP_CONTEXT_SIZE);
    let mut render_keys = primary.clone();
    render_keys.extend(
        context
            .iter()
            .take(MAP_CONTEXT_SIZE)
            .map(|r| view_key(&r.kind, r.id)),
    );
    let mut visible: Vec<_> = all
        .iter()
        .filter(|r| render_keys.contains(&view_key(&r.kind, r.id)))
        .collect();
    w.set_topology_page(page as i32);
    w.set_topology_page_count(pages as i32);
    w.set_topology_page_label(
        format!(
            "{}-{} of {count} {} | {} context assets{}",
            if count == 0 { 0 } else { start + 1 },
            (start + MAP_PAGE_SIZE).min(count),
            match group.as_str() {
                "business" => "businesses",
                "domain" => "domains",
                "server" => "servers",
                "service" => "services",
                _ => "assets",
            },
            render_keys.len() - primary.len(),
            if omitted > 0 {
                format!(" | {omitted} ancestors outside this page; focus an asset to inspect")
            } else {
                String::new()
            }
        )
        .into(),
    );
    // Keep assets from the same business together without changing page membership.
    // Only the bounded render set is traversed; cycles remain guarded by GraphIndex.
    let visible_keys = visible.iter().map(|r| view_key(&r.kind, r.id)).collect();
    visible.sort_by_cached_key(|r| {
        let ancestors = index.walk(&view_keys(&view_key(&r.kind, r.id)), &visible_keys, true);
        let business = ancestors
            .iter()
            .find(|k| k.starts_with("business:"))
            .cloned();
        (business.is_none(), business, r.kind.clone())
    });
    let mut counters = [0usize; 4];
    let visible_servers: BTreeSet<_> = visible
        .iter()
        .filter(|r| r.kind == "server")
        .map(|r| r.id)
        .collect();
    let visible_services: BTreeSet<_> = visible
        .iter()
        .filter(|r| r.kind == "service")
        .map(|r| r.id)
        .collect();
    let mut primary_hosts = HashMap::new();
    for link in links {
        if link.relation_type == "hosted_on"
            && link.source_type == "service"
            && link.target_type == "server"
            && visible_services.contains(&link.source_id)
            && visible_servers.contains(&link.target_id)
        {
            primary_hosts
                .entry(link.source_id)
                .or_insert(link.target_id);
        }
    }
    let mut service_counts = HashMap::new();
    for host in primary_hosts.values() {
        *service_counts.entry(*host).or_insert(0usize) += 1;
    }
    let mut server_rows = HashMap::new();
    let mut next_row = 0;
    for server in visible.iter().filter(|r| r.kind == "server") {
        server_rows.insert(server.id, next_row);
        next_row += service_counts.get(&server.id).copied().unwrap_or(0).max(1);
    }
    let mut service_offsets = HashMap::new();
    counters[2] = next_row;
    counters[3] = next_row;
    let mut locations = HashMap::new();
    let mut nodes = Vec::new();
    for r in visible {
        let col = match r.kind.as_str() {
            "business" => 0,
            "domain" => 1,
            "server" => 2,
            _ => 3,
        };
        let x = 20.0 + col as f32 * 300.0;
        let row = if r.kind == "server" {
            server_rows[&r.id]
        } else if r.kind == "service" && primary_hosts.contains_key(&r.id) {
            let host = primary_hosts[&r.id];
            let offset = service_offsets.entry(host).or_insert(0usize);
            let row = server_rows[&host] + *offset;
            *offset += 1;
            row
        } else {
            let row = counters[col];
            counters[col] += 1;
            row
        };
        let y = 48.0 + row as f32 * NODE_ROW_STEP;
        locations.insert(key(&r.kind, r.id), (x, y));
        nodes.push(TopologyNode {
            id: r.id as i32,
            kind: r.kind.clone().into(),
            label: r.label.clone().into(),
            detail: if collapsed.contains(&view_key(&r.kind, r.id)) {
                format!("{} | Branch collapsed", r.detail)
            } else {
                r.detail.clone()
            }
            .into(),
            px: x,
            py: y,
            grouped: false,
            collapsed: collapsed.contains(&view_key(&r.kind, r.id)),
            child_count: index
                .children
                .get(&view_key(&r.kind, r.id))
                .map(|children| {
                    children
                        .iter()
                        .filter(|child| active_view.contains(*child) && !hidden.contains(*child))
                        .count()
                })
                .unwrap_or(0) as i32,
        });
    }
    // Align upstream lanes with their descendants instead of unrelated insertion order.
    // Reserve distinct rows for shared and cyclic branches to avoid overlapping cards.
    for kind in ["domain", "business"] {
        let mut preferred = Vec::new();
        for (position, node) in nodes.iter().enumerate().filter(|(_, n)| n.kind == kind) {
            let descendants = index.walk(
                &view_keys(&view_key(kind, i64::from(node.id))),
                &visible_keys,
                false,
            );
            let anchor = nodes
                .iter()
                .filter(|n| {
                    if kind == "domain" {
                        n.kind == "server"
                    } else {
                        n.kind == "domain" || n.kind == "server"
                    }
                })
                .filter(|n| descendants.contains(&view_key(n.kind.as_str(), i64::from(n.id))))
                .map(|n| ((n.py - 48.0) / NODE_ROW_STEP) as usize)
                .min();
            preferred.push((
                anchor.unwrap_or(((node.py - 48.0) / NODE_ROW_STEP) as usize),
                position,
            ));
        }
        preferred.sort_unstable();
        let mut occupied = BTreeSet::new();
        for (mut row, position) in preferred {
            while !occupied.insert(row) {
                row += 1;
            }
            nodes[position].py = 48.0 + row as f32 * NODE_ROW_STEP;
            locations.insert(
                key(kind, i64::from(nodes[position].id)),
                (nodes[position].px, nodes[position].py),
            );
        }
        counters[if kind == "domain" { 1 } else { 0 }] = occupied.last().map_or(0, |row| row + 1);
    }
    let resource_labels: HashMap<_, _> = all
        .iter()
        .map(|r| (key(&r.kind, r.id), r.label.as_str()))
        .collect();
    // Assign distinct ports on each node side and separate tracks in each gutter.
    // Long links cross intervening lanes only in the empty space between rows.
    // Read the hosting lane left-to-right as "server hosts service" while preserving
    // the stored "service hosted_on server" relation and its editable record ID.
    let display_links: Vec<_> = links
        .iter()
        .cloned()
        .map(|mut link| {
            if link.relation_type == "hosted_on" {
                std::mem::swap(&mut link.source_type, &mut link.target_type);
                std::mem::swap(&mut link.source_id, &mut link.target_id);
                link.relation_type = "hosts".into();
            }
            link
        })
        .collect();
    let routed = display_links
        .iter()
        .filter_map(|l| {
            let &(sx, sy) = locations.get(&key(&l.source_type, l.source_id))?;
            let &(tx, ty) = locations.get(&key(&l.target_type, l.target_id))?;
            let sc = ((sx - 20.0) / 300.0) as usize;
            let tc = ((tx - 20.0) / 300.0) as usize;
            let sr = sc <= tc;
            let tr = sc >= tc;
            Some((
                l,
                sx,
                sy,
                tx,
                ty,
                sr,
                tr,
                if sr { sc } else { sc - 1 },
                if tr { tc } else { tc - 1 },
            ))
        })
        .collect::<Vec<_>>();
    let mut ports = HashMap::new();
    let mut gutters = HashMap::new();
    let mut rails = HashMap::new();
    for (l, _, sy, _, _, sr, tr, sg, tg) in &routed {
        *ports
            .entry((key(&l.source_type, l.source_id), *sr))
            .or_insert(0usize) += 1;
        *ports
            .entry((key(&l.target_type, l.target_id), *tr))
            .or_insert(0usize) += 1;
        *gutters.entry(*sg).or_insert(0usize) += 1;
        if sg != tg {
            *gutters.entry(*tg).or_insert(0usize) += 1;
            *rails.entry(*sy as i32).or_insert(0usize) += 1;
        }
    }
    let mut used_ports = HashMap::new();
    let mut used_gutters = HashMap::new();
    let mut used_rails = HashMap::new();
    let contained_domains: BTreeSet<_> = links
        .iter()
        .filter(|link| link.relation_type == "contains")
        .map(|link| link.target_id)
        .collect();
    let mut edges = Vec::new();
    for (l, sx, sy, tx, ty, sr, tr, sg, tg) in routed {
        let mut port = |kind: &str, id, side| {
            let k = (key(kind, id), side);
            let i = used_ports.entry(k.clone()).or_insert(0usize);
            *i += 1;
            8.0 + *i as f32 * 50.0 / (ports[&k] + 1) as f32
        };
        let source_y = sy + port(&l.source_type, l.source_id, sr);
        let target_y = ty + port(&l.target_type, l.target_id, tr);
        let mut track = |gap| {
            let i = used_gutters.entry(gap).or_insert(0usize);
            *i += 1;
            20.0 + gap as f32 * 300.0 + 220.0 + 8.0 + *i as f32 * 64.0 / (gutters[&gap] + 1) as f32
        };
        let mx = track(sg);
        let mx2 = if sg == tg { mx } else { track(tg) };
        let route_y = if sg == tg {
            target_y
        } else {
            let row = sy as i32;
            let i = used_rails.entry(row).or_insert(0usize);
            *i += 1;
            // Keep cross-lane tracks inside the 18px gap between 90px nodes.
            sy + 92.0 + *i as f32 * 14.0 / (rails[&row] + 1) as f32
        };
        edges.push(TopologyEdge {
            id: l.id as i32,
            label: format!(
                "{} -> {} -> {}",
                resource_labels[&key(&l.source_type, l.source_id)],
                relation_name(&l.relation_type),
                resource_labels[&key(&l.target_type, l.target_id)]
            )
            .into(),
            structural: matches!(
                l.relation_type.as_str(),
                "hosts" | "origin_on" | "resolves_to" | "contains"
            ) || (l.relation_type == "owns"
                && l.target_type == "domain"
                && !contained_domains.contains(&l.target_id)),
            source_key: format!("{}:{}", l.source_type, l.source_id).into(),
            target_key: format!("{}:{}", l.target_type, l.target_id).into(),
            caption: relation_name(&l.relation_type).into(),
            sx: sx + if sr { 220.0 } else { 0.0 },
            sy: source_y,
            tx: tx + if tr { 220.0 } else { 0.0 },
            ty: target_y,
            mx,
            mx2,
            route_y,
            reverse: tr,
            editable: true,
        });
    }
    w.set_topology_height(80.0 + counters.into_iter().max().unwrap_or(0) as f32 * NODE_ROW_STEP);
    refresh_search(w, all);
    let omitted_edges = edges.len().saturating_sub(MAP_EDGE_BUDGET);
    if omitted_edges > 0 {
        edges.sort_by_key(|edge| {
            if !focus.is_empty() && (edge.source_key == focus || edge.target_key == focus) {
                0
            } else if edge.structural {
                1
            } else {
                2
            }
        });
        edges.truncate(MAP_EDGE_BUDGET);
    }
    w.set_topology_nodes(ModelRc::new(VecModel::from(nodes)));
    w.set_topology_edges(ModelRc::new(VecModel::from(edges)));
    w.set_topology_status(format!("{total} assets in scope. Select a node to trace links; + / - expands or collapses its branch.{}",if omitted_edges>0 {format!(" {omitted_edges} additional links omitted here; focus an asset to inspect its connections.")} else {String::new()}).into());
    Ok(())
}
fn refresh_search(w: &AppWindow, all: &[Resource]) {
    // Search all loaded assets, independent of group, page and hidden diagram nodes.
    let resource_query = w.get_topology_query().trim().to_lowercase();
    let searchable: Vec<_> = all
        .iter()
        .filter(|r| {
            resource_query.is_empty()
                || format!("{} {} {}", r.kind, r.label, r.detail)
                    .to_lowercase()
                    .contains(&resource_query)
        })
        .collect();
    w.set_topology_node_choices(ModelRc::new(VecModel::from(
        searchable
            .iter()
            .map(|r| format!("{}: {}", r.kind, r.label).into())
            .collect::<Vec<_>>(),
    )));
    w.set_topology_node_choice_keys(ModelRc::new(VecModel::from(
        searchable
            .iter()
            .map(|r| format!("{}:{}", r.kind, r.id).into())
            .collect::<Vec<_>>(),
    )));
}

fn report(w: &AppWindow, result: Result<(), StorageError>) {
    if let Err(e) = result {
        w.set_topology_status(e.to_string().into());
    }
}
/// Selections must not carry over between the real and in-memory workspaces.
pub fn clear_selection(w: &AppWindow) {
    w.set_workspace_detail_open(false);
    w.set_workspace_search_open(false);
    w.set_workspace_reminder_key("".into());
    w.set_workspace_search_query("".into());
    w.set_workspace_query("".into());
    w.set_workspace_error("".into());
    w.set_workspace_reminder_filter(0);
    w.set_business_editor_open(false);
    w.set_topology_group("".into());
    w.set_topology_page(0);
    w.set_topology_view_hidden("".into());
    w.set_topology_view_collapsed("".into());
    w.set_topology_view_focus("".into());
    w.set_topology_view_expanded("".into());
    w.set_business_id(0);
    w.set_business_name("".into());
    w.set_business_tags("".into());
    w.set_business_notes("".into());
    w.set_business_hidden(false);
    w.set_topology_filter(0);
    w.set_topology_query("".into());
    w.set_topology_link(0);
    w.set_topology_notes("".into());
    w.set_topology_source(0);
    w.set_topology_target(0);
    w.set_topology_relation(0);
}
pub fn setup(window: &AppWindow, repo: Rc<RefCell<Repository>>) {
    let cache = Rc::new(GraphCache::default());
    let weak = window.as_weak();
    let r = repo.clone();
    let view_cache = cache.clone();
    window.on_topology_view_action(move |action, selected| {
        let Some(w) = weak.upgrade() else { return };
        let mut hidden = view_keys(&w.get_topology_view_hidden());
        let mut collapsed = view_keys(&w.get_topology_view_collapsed());
        if action != 9 && action != 10 {
            w.set_topology_page(0);
        }
        match action {
            0 => {
                w.set_topology_group("".into());
                hidden.clear();
                collapsed.clear();
                w.set_topology_view_focus("".into());
                w.set_topology_view_expanded("".into());
            }
            1 => {
                w.set_topology_view_focus(selected.clone());
                w.set_topology_view_expanded("".into());
            }
            2 => {
                collapsed.insert(selected.to_string());
            }
            3 => {
                collapsed.remove(selected.as_str());
                if !w.get_topology_view_focus().is_empty() {
                    let mut expanded = view_keys(&w.get_topology_view_expanded());
                    expanded.insert(selected.to_string());
                    w.set_topology_view_expanded(
                        expanded.into_iter().collect::<Vec<_>>().join("\n").into(),
                    );
                }
            }
            4 => {
                hidden.insert(selected.to_string());
            }
            5 => {
                hidden.remove(selected.as_str());
                collapsed.remove(selected.as_str());
            }
            6 => {
                // Explicit search navigation can recover a hidden asset in another business.
                hidden.clear();
                collapsed.clear();
                w.set_topology_filter(0);
                w.set_topology_view_focus(selected.clone());
                w.set_topology_view_expanded("".into());
            }
            7 => {
                w.set_topology_group("all".into());
            }
            8 if MAP_KINDS.contains(&selected.as_str()) => {
                w.set_topology_group(selected.clone());
                w.set_topology_view_focus("".into());
                w.set_topology_view_expanded("".into());
            }
            9 => {
                w.set_topology_page(w.get_topology_page().saturating_sub(1).max(0));
            }
            10 => {
                w.set_topology_page(w.get_topology_page().saturating_add(1));
            }
            _ => return,
        }
        if action == 1 || action == 6 {
            w.set_topology_group("all".into());
        }
        w.set_topology_view_hidden(hidden.into_iter().collect::<Vec<_>>().join("\n").into());
        w.set_topology_view_collapsed(collapsed.into_iter().collect::<Vec<_>>().join("\n").into());
        report(&w, refresh_cached(&w, &r.borrow(), &view_cache));
    });
    let weak = window.as_weak();
    let r = repo.clone();
    let refresh_cache = cache.clone();
    window.on_topology_refresh(move || {
        if let Some(w) = weak.upgrade() {
            report(&w, refresh_cached(&w, &r.borrow(), &refresh_cache));
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_topology_search(move || {
        if let Some(w) = weak.upgrade() {
            match snapshot(&w, &r.borrow(), &cache) {
                Ok(data) => refresh_search(&w, &data.all),
                Err(error) => w.set_topology_status(error.to_string().into()),
            }
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_business_select(move |id| {
        let Some(w) = weak.upgrade() else { return };
        w.set_business_id(id);
        w.set_business_name("".into());
        w.set_business_tags("".into());
        w.set_business_notes("".into());
        w.set_business_context(Default::default());
        let result = (|| {
            let r = r.borrow();
            let mut stmt = r
                .connection
                .prepare("SELECT name,tags,notes FROM businesses WHERE id=?1")?;
            if id != 0 {
                let (name, tags, notes) = stmt.query_row([id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })?;
                w.set_business_name(name.into());
                w.set_business_tags(tags.into());
                w.set_business_notes(notes.into());
                w.set_business_context(r.asset_context("business", i64::from(id))?.form());
            }
            if id != 0
                && let Some(event) = r.resource_history("business", i64::from(id))?.first()
            {
                w.set_topology_status(
                    format!(
                        "{} | {} | {}",
                        event.occurred_at, event.action, event.summary
                    )
                    .into(),
                );
            }
            Ok(())
        })();
        report(&w, result);
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_business_save(move ||{let Some(w)=weak.upgrade()else{return};let result=(||{let id=r.borrow_mut().save_business_with_context(i64::from(w.get_business_id()),w.get_business_name().as_str(),w.get_business_tags().as_str(),w.get_business_notes().as_str(),Some(&w.get_business_context()))?;w.set_business_id(id as i32);w.invoke_business_select(id as i32);refresh(&w,&r.borrow())?;w.set_topology_status("Business saved. Assign it in a domain or service, or add an Owns link in Connections.".into());Ok(())})();report(&w,result);});
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_business_hide(move ||{let Some(w)=weak.upgrade()else{return};let result=(||{let n=r.borrow().connection.execute("UPDATE businesses SET archived_at=CASE WHEN ?1 THEN NULL ELSE CURRENT_TIMESTAMP END WHERE id=?2",params![w.get_business_hidden(),w.get_business_id()])?;if n!=1{return Err(invalid("Select an existing business"));}w.set_business_id(0);refresh(&w,&r.borrow())})();report(&w,result);});
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_topology_open(move |kind, id| {
        let Some(w) = weak.upgrade() else { return };
        if kind == "business" {
            w.set_business_hidden(false);
            w.set_business_id(0);
            w.invoke_tab_selected(6);
            w.invoke_business_select(id);
        } else if kind == "domain" || kind == "service" {
            w.invoke_tab_selected(if kind == "domain" { 5 } else { 4 });
            w.invoke_inventory_select(id);
            w.set_inventory_editor_requested(true);
        } else {
            let result = (|| {
                let servers = r.borrow().server_records()?;
                let s = servers
                    .iter()
                    .find(|s| s.id == i64::from(id))
                    .ok_or_else(|| invalid("Server no longer exists"))?;
                w.invoke_tab_selected(0);
                w.set_editing_id(id);
                w.invoke_server_context_load(id);
                w.set_editing_name(s.name.clone().into());
                w.set_editing_ip_address(s.ip_address.clone().into());
                w.set_editing_environment(s.environment.clone().into());
                w.set_editing_status(s.status.clone().into());
                w.set_editing_purpose(s.purpose.clone().into());
                w.set_editing_tags(s.tags.join(", ").into());
                w.set_editing_ports(s.ports.clone().into());
                w.set_server_editor_open(true);
                Ok(())
            })();
            report(&w, result);
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_topology_save_link(move || {
        let Some(w) = weak.upgrade() else { return };
        let result = (|| {
            let all = resources(&r.borrow())?;
            let source = all
                .get(w.get_topology_source() as usize)
                .ok_or_else(|| invalid("Choose a source resource"))?;
            let target = all
                .get(w.get_topology_target() as usize)
                .ok_or_else(|| invalid("Choose a target resource"))?;
            let relation = RELATIONS
                .get(w.get_topology_relation() as usize)
                .ok_or_else(|| invalid("Choose a relationship type"))?;
            r.borrow_mut().save_resource_link(
                i64::from(w.get_topology_link()),
                &source.kind,
                source.id,
                &target.kind,
                target.id,
                relation,
                w.get_topology_notes().as_str(),
            )?;
            w.set_topology_link(0);
            w.set_topology_notes("".into());
            refresh(&w, &r.borrow())
        })();
        report(&w, result);
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_topology_select_link(move |id| {
        let Some(w) = weak.upgrade() else { return };
        let result = (|| {
            let all = resources(&r.borrow())?;
            let links = r.borrow().resource_links()?;
            let l = links
                .iter()
                .find(|l| l.id == i64::from(id))
                .ok_or_else(|| invalid("Relationship no longer exists"))?;
            let a = all
                .iter()
                .position(|v| v.kind == l.source_type && v.id == l.source_id)
                .ok_or_else(|| invalid("Source is hidden"))?;
            let b = all
                .iter()
                .position(|v| v.kind == l.target_type && v.id == l.target_id)
                .ok_or_else(|| invalid("Target is hidden"))?;
            w.set_topology_source(a as i32);
            w.set_topology_target(b as i32);
            w.set_topology_relation(
                RELATIONS
                    .iter()
                    .position(|v| *v == l.relation_type)
                    .unwrap_or(9) as i32,
            );
            w.set_topology_notes(l.notes.clone().into());
            w.set_topology_link(id);
            Ok(())
        })();
        report(&w, result);
    });
    let weak = window.as_weak();
    let r = repo;
    window.on_topology_remove_link(move || {
        let Some(w) = weak.upgrade() else { return };
        let result = (|| {
            r.borrow_mut()
                .delete_resource_link(i64::from(w.get_topology_link()))?;
            w.set_topology_link(0);
            refresh(&w, &r.borrow())
        })();
        report(&w, result);
    });
}

/// Called only while constructing or explicitly resetting the in-memory demo.
pub fn reset_demo(repo: &mut Repository) -> Result<(), StorageError> {
    repo.connection.execute_batch("DELETE FROM resource_links; DELETE FROM operational_relations; DELETE FROM operational_inventory; DELETE FROM businesses;")?;
    repo.reset_demo_fixture()?;
    let business = repo.save_business(
        0,
        "Customer platform",
        "production, customer-facing",
        "Fictional business: portal, API, PostgreSQL and recovery",
    )?;
    let servers = repo.server_records()?;
    let host = |name: &str| {
        servers
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.id)
            .ok_or_else(|| invalid("Demo host missing"))
    };
    let edge = host("customer-edge-01")?;
    let api = host("api-prod-01")?;
    let db = host("postgres-primary")?;
    let backup = host("backup-01")?;
    let demo_expiry: String =
        repo.connection
            .query_row("SELECT date('now','localtime','+12 days')", [], |r| {
                r.get(0)
            })?;
    let domain = repo.save_inventory(
        0,
        1,
        Details {
            name: "example.test".into(),
            business: "Customer platform".into(),
            registrar: "Example registrar".into(),
            registered: "2026-01-01".into(),
            expires: demo_expiry,
            ..Default::default()
        },
        &[],
        None,
    )?;
    let portal = repo.save_inventory(
        0,
        1,
        Details {
            name: "app.example.test".into(),
            parent: "example.test".into(),
            business: "Customer platform".into(),
            cdn: "Cloudflare (demo)".into(),
            ..Default::default()
        },
        &[edge],
        None,
    )?;
    let api_domain = repo.save_inventory(
        0,
        1,
        Details {
            name: "api.example.test".into(),
            parent: "example.test".into(),
            business: "Customer platform".into(),
            cdn: "Cloudflare (demo)".into(),
            ..Default::default()
        },
        &[api],
        None,
    )?;
    let mut saved = Vec::new();
    for (name, port, protocol, host, version) in [
        ("Customer HTTPS", "443", "HTTPS", edge, "1.26"),
        ("Orders API", "8080", "HTTP", api, "2.4"),
        ("PostgreSQL primary", "5432", "PostgreSQL", db, "16.4"),
        ("PostgreSQL replica", "5432", "PostgreSQL", backup, "16.4"),
    ] {
        saved.push(repo.save_inventory(
            0,
            0,
            Details {
                name: name.into(),
                ports: port.into(),
                protocol: protocol.into(),
                transport: "TCP".into(),
                version: version.into(),
                business: "Customer platform".into(),
                notes: "Fictional demo data".into(),
                ..Default::default()
            },
            &[host],
            None,
        )?);
    }
    for (kind, from, to, rel) in [
        ("domain", domain, portal, "contains"),
        ("domain", domain, api_domain, "contains"),
    ] {
        repo.save_resource_link(0, kind, from, kind, to, rel, "")?;
    }
    repo.save_resource_link(0, "business", business, "domain", domain, "owns", "")?;
    for (a, b, relation, note) in [
        (saved[0], saved[1], "depends_on", "Portal calls the API"),
        (
            saved[1],
            saved[2],
            "depends_on",
            "API reads and writes orders",
        ),
        (saved[2], saved[3], "replicates_to", "Streaming replication"),
        (
            saved[2],
            saved[3],
            "fails_over_to",
            "Promote replica during recovery",
        ),
        (
            saved[0],
            saved[1],
            "balances_to",
            "Example upstream routing",
        ),
    ] {
        repo.save_resource_link(0, "service", a, "service", b, relation, note)?;
    }
    let context = crate::AssetContextForm {
        owner: "Alex (demo)".into(),
        backup_contact: "Casey (demo)".into(),
        environment: "Production".into(),
        documentation_state: 1,
        checked_now: true,
        reviewer: "Alex (demo)".into(),
        source: "Fictional demo; replace with your own information".into(),
        ..Default::default()
    };
    let tx = repo.connection.transaction()?;
    crate::asset_context::save_context(&tx, "business", business, Some(&context))?;
    for server in &servers {
        crate::asset_context::save_context(&tx, "server", server.id, Some(&context))?;
    }
    for (kind, id) in [
        ("domain", domain),
        ("domain", portal),
        ("domain", api_domain),
    ]
    .into_iter()
    .chain(saved.iter().map(|id| ("service", *id)))
    {
        crate::asset_context::save_context(&tx, kind, id, Some(&context))?;
    }
    tx.execute("UPDATE asset_context SET verified_at=NULL,verified_by='' WHERE resource_type='server' AND resource_id=?1", [servers[0].id])?;
    tx.commit()?;
    Ok(())
}

/// Synthetic scale data for headless tests and explicitly requested in-memory debug demos.
#[cfg(any(test, debug_assertions))]
pub(crate) fn seed_scale_fixture(
    repo: &mut Repository,
    servers: usize,
) -> Result<(), StorageError> {
    let tx = repo.connection.transaction()?;
    let mut businesses = Vec::new();
    for i in 0..10 {
        tx.execute("INSERT INTO businesses(name,tags,notes) VALUES(?1,'scale fixture','Fictional test data')", [format!("Scale business {i:02}")])?;
        businesses.push(tx.last_insert_rowid());
    }
    for i in 0..servers.min(1000) {
        tx.execute("INSERT INTO server_records(name,purpose,tags,ip_address,ports,environment,status,position) VALUES(?1,'Synthetic origin','scale',?2,'22','production','active',?3)", params![format!("scale-server-{i:04}"),format!("10.42.{}.{}",i/250,i%250+1),i as i64+100])?;
        let host = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO operational_inventory(kind,data) VALUES(1,?1)",
            [serde_json::to_string(&Details {
                name: format!("scale-{i:04}.example.test"),
                ..Default::default()
            })?],
        )?;
        let domain = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO operational_inventory(kind,data) VALUES(0,?1)",
            [serde_json::to_string(&Details {
                name: format!("scale-api-{i:04}"),
                ports: "443".into(),
                protocol: "HTTPS".into(),
                ..Default::default()
            })?],
        )?;
        let service = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO operational_hosts(inventory_id,server_id) VALUES(?1,?2)",
            params![service, host],
        )?;
        for (st, si, tt, ti, relation) in [
            ("business", businesses[i % 10], "domain", domain, "owns"),
            ("domain", domain, "server", host, "origin_on"),
            ("service", service, "server", host, "hosted_on"),
        ] {
            tx.execute("INSERT OR IGNORE INTO resource_links(source_type,source_id,target_type,target_id,relation_type,notes) VALUES(?1,?2,?3,?4,?5,'Synthetic fixture')",params![st,si,tt,ti,relation])?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;
    #[test]
    fn graph_views_keep_paths_and_shared_hosts_without_changing_records() -> Result<(), StorageError>
    {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repository = Repository::in_memory()?;
        reset_demo(&mut repository)?;
        let repo = Rc::new(RefCell::new(repository));
        setup(&w, repo.clone());
        w.invoke_topology_refresh();
        let original = w.get_topology_nodes().row_count();
        let links = repo.borrow().resource_links()?;
        let entries = repo.borrow().inventory_entries()?;
        let server = w
            .get_topology_nodes()
            .iter()
            .find(|n| n.kind == "server")
            .expect("server");
        let selected = view_key("server", server.id as i64);
        w.invoke_topology_view_action(4, selected.clone().into());
        assert_eq!(w.get_topology_nodes().row_count(), original - 1);
        assert_eq!(w.get_topology_hidden_count(), 1);
        assert_eq!(w.get_topology_recovery_choices().row_count(), 1);
        w.invoke_topology_view_action(5, selected.clone().into());
        assert_eq!(w.get_topology_nodes().row_count(), original);
        w.invoke_topology_view_action(1, selected.clone().into());
        assert!(w.get_topology_nodes().row_count() < original);
        assert!(
            w.get_topology_nodes()
                .iter()
                .any(|n| n.kind == "server" && n.id == server.id)
        );
        // One-level expansion adds neighbors without discarding the current focus.
        let neighbor = w
            .get_topology_nodes()
            .iter()
            .find(|n| n.kind == "service")
            .expect("hosted service");
        w.invoke_topology_view_action(3, format!("service:{}", neighbor.id).into());
        assert!(!w.get_topology_view_focus().is_empty());
        assert!(
            w.get_topology_view_expanded()
                .contains(&format!("service:{}", neighbor.id))
        );
        w.invoke_topology_view_action(0, "".into());
        assert_eq!(w.get_topology_nodes().row_count(), original);
        w.invoke_topology_view_action(2, selected.into());
        w.invoke_topology_view_action(0, "".into());
        assert_eq!(w.get_topology_nodes().row_count(), original);
        assert_eq!(repo.borrow().resource_links()?, links);
        assert_eq!(repo.borrow().inventory_entries()?.len(), entries.len());
        assert_eq!(w.get_topology_recovery_choices().row_count(), 0);
        Ok(())
    }

    #[test]
    fn thousand_servers_are_browsable_searchable_and_foldable() -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        use std::time::Instant;
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repository = Repository::in_memory()?;
        reset_demo(&mut repository)?;
        seed_scale_fixture(&mut repository, 1000)?;
        let repo = Rc::new(RefCell::new(repository));
        setup(&w, repo.clone());
        let started = Instant::now();
        w.invoke_topology_refresh();
        let summary_ms = started.elapsed().as_millis();
        assert!(w.get_topology_overview());
        assert_eq!(
            w.get_topology_nodes()
                .iter()
                .map(|node| node.child_count as usize)
                .sum::<usize>(),
            3026
        );
        w.set_active_tab(7);
        w.window().set_size(slint::PhysicalSize::new(1440, 1000));
        w.show().expect("show map");
        ElementHandle::find_by_accessible_label(&w, "Open server group")
            .next()
            .expect("group button")
            .invoke_accessible_default_action();
        assert_eq!(w.get_topology_group(), "server");
        assert_eq!(w.get_topology_page_count(), 13);
        let mut visited = BTreeSet::new();
        let started = Instant::now();
        for page in 0..w.get_topology_page_count() {
            assert_eq!(w.get_topology_page(), page);
            assert!(w.get_topology_nodes().row_count() <= MAP_PAGE_SIZE + MAP_CONTEXT_SIZE);
            for node in w
                .get_topology_nodes()
                .iter()
                .filter(|node| node.kind == "server")
            {
                assert!(visited.insert(node.id), "duplicate primary server");
            }
            if page + 1 < w.get_topology_page_count() {
                w.invoke_topology_view_action(10, "".into());
            }
        }
        let paging_ms = started.elapsed().as_millis();
        assert_eq!(visited.len(), 1008);
        // Search does not rebuild or reset the map page/model.
        let page = w.get_topology_page();
        let before = w.get_topology_nodes().row_data(0).expect("first row");
        let started = Instant::now();
        w.set_topology_query("scale-api-0999".into());
        w.invoke_topology_search();
        let search_ms = started.elapsed().as_millis();
        assert_eq!(w.get_topology_page(), page);
        assert_eq!(
            w.get_topology_nodes().row_data(0).expect("unchanged row"),
            before
        );
        let target = w
            .get_topology_node_choice_keys()
            .row_data(0)
            .expect("search target");
        w.invoke_topology_view_action(6, target);
        assert_eq!(
            w.get_topology_nodes().row_count(),
            4,
            "business/domain/server/service path"
        );
        let links_before = repo.borrow().resource_links()?;
        let started = Instant::now();
        ElementHandle::find_by_accessible_label(&w, "Collapse branch scale-server-0999")
            .next()
            .expect("inline fold button")
            .invoke_accessible_default_action();
        assert!(
            !w.get_topology_nodes()
                .iter()
                .any(|node| node.label == "scale-api-0999")
        );
        ElementHandle::find_by_accessible_label(&w, "Expand branch scale-server-0999")
            .next()
            .expect("inline expand button")
            .invoke_accessible_default_action();
        assert!(
            w.get_topology_nodes()
                .iter()
                .any(|node| node.label == "scale-api-0999")
        );
        let fold_ms = started.elapsed().as_millis();
        assert_eq!(repo.borrow().resource_links()?, links_before);
        println!(
            "GRAPH_SCALE servers=1008 total=3026 summary_ms={summary_ms} pages=13 paging_total_ms={paging_ms} search_ms={search_ms} collapse_expand_ms={fold_ms} render_budget=160"
        );
        Ok(())
    }

    #[test]
    fn dense_dependencies_keep_rendering_bounded_and_report_omissions() -> Result<(), StorageError>
    {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repo = Repository::in_memory()?;
        reset_demo(&mut repo)?;
        seed_scale_fixture(&mut repo, 70)?;
        let services: Vec<_> = repo
            .inventory_entries()?
            .into_iter()
            .filter(|entry| entry.kind == 0)
            .map(|entry| entry.id)
            .collect();
        let tx = repo.connection.transaction()?;
        for source in &services {
            for target in &services {
                if source != target {
                    tx.execute("INSERT OR IGNORE INTO resource_links(source_type,source_id,target_type,target_id,relation_type,notes) VALUES('service',?1,'service',?2,'depends_on','Synthetic dense fixture')",params![source,target])?;
                }
            }
        }
        tx.commit()?;
        w.set_topology_group("service".into());
        refresh(&w, &repo)?;
        assert!(w.get_topology_nodes().row_count() <= MAP_PAGE_SIZE + MAP_CONTEXT_SIZE);
        assert_eq!(w.get_topology_edges().row_count(), MAP_EDGE_BUDGET);
        assert!(w.get_topology_status().contains("additional links omitted"));
        let focus = view_key("service", *services.last().expect("service"));
        w.set_topology_view_focus(focus.clone().into());
        refresh(&w, &repo)?;
        assert_eq!(
            w.get_topology_edges()
                .iter()
                .filter(
                    |edge| edge.source_key == focus.as_str() || edge.target_key == focus.as_str()
                )
                .count(),
            repo.resource_links()?
                .iter()
                .filter(|link| view_key(&link.source_type, link.source_id) == focus
                    || view_key(&link.target_type, link.target_id) == focus)
                .count(),
            "focused links take priority over peer-to-peer links"
        );

        let nodes: BTreeSet<_> = w
            .get_topology_nodes()
            .iter()
            .map(|node| view_key(node.kind.as_str(), i64::from(node.id)))
            .collect();
        for edge in w.get_topology_edges().iter() {
            assert!(
                nodes.contains(edge.source_key.as_str())
                    && nodes.contains(edge.target_key.as_str())
            );
        }
        Ok(())
    }

    #[test]
    fn cached_map_invalidates_after_edits_and_workspace_switch() -> Result<(), StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repo = Repository::in_memory()?;
        reset_demo(&mut repo)?;
        let cache = GraphCache::default();
        let first = snapshot(&w, &repo, &cache)?;
        assert!(Rc::ptr_eq(&first, &snapshot(&w, &repo, &cache)?));
        let business = repo.businesses()?.remove(0);
        repo.save_business(business.id, "Changed business", "", "")?;
        let changed = snapshot(&w, &repo, &cache)?;
        assert!(!Rc::ptr_eq(&first, &changed));
        assert!(
            changed
                .all
                .iter()
                .any(|asset| asset.label == "Changed business")
        );
        w.set_demo_mode(true);
        assert!(!Rc::ptr_eq(&changed, &snapshot(&w, &repo, &cache)?));
        Ok(())
    }

    #[test]
    fn indexed_graph_walk_handles_deep_cycles_and_shared_origins() {
        use crate::relationships::ResourceLink;
        let mut links = Vec::new();
        for i in 0..1000 {
            links.push(ResourceLink {
                id: i,
                source_type: "domain".into(),
                source_id: i,
                target_type: "domain".into(),
                target_id: (i + 1) % 1000,
                relation_type: "contains".into(),
                notes: String::new(),
            });
        }
        let active = (0..1000).map(|i| view_key("domain", i)).collect();
        let index = GraphIndex::new(&links);
        assert_eq!(
            index.walk(&view_keys("domain:0"), &active, true).len(),
            1000
        );
        let shown = indexed_subset(
            &index,
            &active,
            "",
            &BTreeSet::new(),
            &view_keys("domain:0"),
        );
        assert_eq!(shown, view_keys("domain:0"));
        links.clear();
        for i in 1..=2 {
            links.push(ResourceLink {
                id: i,
                source_type: "domain".into(),
                source_id: i,
                target_type: "server".into(),
                target_id: 1,
                relation_type: "origin_on".into(),
                notes: String::new(),
            });
        }
        links.push(ResourceLink {
            id: 3,
            source_type: "service".into(),
            source_id: 1,
            target_type: "server".into(),
            target_id: 1,
            relation_type: "hosted_on".into(),
            notes: String::new(),
        });
        let active = view_keys("domain:1\ndomain:2\nserver:1\nservice:1");
        let shown = indexed_subset(
            &GraphIndex::new(&links),
            &active,
            "",
            &BTreeSet::new(),
            &view_keys("domain:1"),
        );
        assert!(shown.contains("server:1") && shown.contains("service:1"));
        let folded = indexed_subset(
            &GraphIndex::new(&links),
            &active,
            "",
            &BTreeSet::new(),
            &view_keys("domain:1\ndomain:2\nserver:1"),
        );
        assert!(!folded.contains("server:1") && !folded.contains("service:1"));
    }

    #[test]
    fn full_workspace_search_can_focus_a_resource_beyond_render_limit() -> Result<(), StorageError>
    {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repository = Repository::in_memory()?;
        reset_demo(&mut repository)?;
        for index in 0..1024 {
            repository.save_inventory(
                0,
                1,
                Details {
                    name: format!("scale-{index:03}.example.test"),
                    ..Default::default()
                },
                &[],
                None,
            )?;
        }
        let repo = Rc::new(RefCell::new(repository));
        setup(&w, repo.clone());
        w.invoke_topology_refresh();
        assert!(w.get_topology_overview());
        assert_eq!(w.get_topology_nodes().row_count(), 4);
        assert!(w.get_topology_nodes().iter().all(|node| node.grouped));
        w.set_topology_query("scale-1023".into());
        w.invoke_topology_refresh();
        assert_eq!(w.get_topology_node_choices().row_count(), 1);
        let target = w
            .get_topology_node_choice_keys()
            .row_data(0)
            .expect("search result");
        w.invoke_topology_view_action(6, target);
        assert_eq!(w.get_topology_nodes().row_count(), 1);
        assert_eq!(
            w.get_topology_nodes()
                .row_data(0)
                .expect("focused node")
                .label,
            "scale-1023.example.test"
        );
        Ok(())
    }

    #[test]
    fn collapsed_host_preserves_shared_service_and_focus_preserves_ancestors() {
        use crate::relationships::ResourceLink;
        let link = |source: &str, sid, target: &str, tid, relation: &str| ResourceLink {
            id: 0,
            source_type: source.into(),
            source_id: sid,
            target_type: target.into(),
            target_id: tid,
            relation_type: relation.into(),
            notes: String::new(),
        };
        let links = vec![
            link("business", 1, "domain", 1, "owns"),
            link("domain", 1, "server", 1, "origin_on"),
            link("service", 1, "server", 1, "hosted_on"),
            link("service", 2, "server", 1, "hosted_on"),
            link("service", 2, "server", 2, "hosted_on"),
        ];
        let active = view_keys("business:1\ndomain:1\nserver:1\nserver:2\nservice:1\nservice:2");
        let collapsed = view_keys("server:1");
        let shown = view_subset(&active, &links, "", &BTreeSet::new(), &collapsed);
        assert!(!shown.contains("service:1"));
        assert!(shown.contains("service:2"));
        assert!(shown.contains("server:1"));
        let focused = view_subset(
            &active,
            &links,
            "service:1",
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        for node in ["business:1", "domain:1", "server:1", "service:1"] {
            assert!(focused.contains(node), "Missing {node}");
        }
        assert!(!focused.contains("server:2"));
        let both = view_subset(
            &active,
            &links,
            "",
            &BTreeSet::new(),
            &view_keys("server:1\nserver:2"),
        );
        assert!(!both.contains("service:2"));
    }

    #[test]
    fn demo_reset_and_graph_edits_share_inventory() -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        reset_demo(&mut repo)?;
        assert_eq!(repo.businesses()?.len(), 1);
        let entries = repo.inventory_entries()?;
        assert_eq!(entries.iter().filter(|e| e.kind == 1).count(), 3);
        assert_eq!(entries.iter().filter(|e| e.kind == 0).count(), 4);
        for relation in [
            "owns",
            "contains",
            "origin_on",
            "hosted_on",
            "depends_on",
            "replicates_to",
            "fails_over_to",
            "balances_to",
        ] {
            assert!(
                repo.resource_links()?
                    .iter()
                    .any(|l| l.relation_type == relation),
                "Missing {relation}"
            );
        }
        let service = entries
            .iter()
            .find(|e| e.details.name == "Orders API")
            .expect("API");
        let host = repo
            .server_records()?
            .into_iter()
            .find(|s| s.name == "backup-01")
            .expect("backup")
            .id;
        let link = repo.save_resource_link(
            0,
            "service",
            service.id,
            "server",
            host,
            "hosted_on",
            "additional host",
        )?;
        assert!(
            repo.inventory_entries()?
                .iter()
                .find(|e| e.id == service.id)
                .expect("service")
                .hosts
                .contains(&host)
        );
        let other_host = repo
            .server_records()?
            .into_iter()
            .find(|s| s.name == "customer-edge-01")
            .expect("edge")
            .id;
        assert_eq!(
            repo.save_resource_link(
                link,
                "service",
                service.id,
                "server",
                other_host,
                "hosted_on",
                "moved"
            )?,
            link
        );
        let moved = repo
            .inventory_entries()?
            .into_iter()
            .find(|e| e.id == service.id)
            .expect("service");
        assert!(!moved.hosts.contains(&host));
        assert!(moved.hosts.contains(&other_host));
        // An invalid edit must roll back both representations.
        assert!(
            repo.save_resource_link(
                link,
                "service",
                service.id,
                "server",
                i64::MAX,
                "hosted_on",
                ""
            )
            .is_err()
        );
        assert!(
            repo.inventory_entries()?
                .into_iter()
                .find(|e| e.id == service.id)
                .expect("service")
                .hosts
                .contains(&other_host)
        );
        repo.delete_resource_link(link)?;
        assert!(
            !repo
                .inventory_entries()?
                .iter()
                .find(|e| e.id == service.id)
                .expect("service")
                .hosts
                .contains(&host)
        );
        let dependency = repo
            .resource_links()?
            .into_iter()
            .find(|l| l.relation_type == "depends_on")
            .expect("dependency");
        repo.save_resource_link(
            dependency.id,
            "service",
            dependency.source_id,
            "service",
            dependency.target_id,
            "related_to",
            "changed",
        )?;
        assert!(
            repo.resource_links()?
                .iter()
                .any(|l| l.id == dependency.id && l.relation_type == "related_to")
        );
        repo.delete_resource_link(dependency.id)?;
        let count:i64=repo.connection.query_row("SELECT COUNT(*) FROM operational_relations WHERE source_id=?1 AND target_id=?2 AND kind=0",params![dependency.source_id,dependency.target_id],|r|r.get(0))?;
        assert_eq!(count, 0);
        let root = entries
            .iter()
            .find(|e| e.details.name == "example.test")
            .expect("root");
        let child = entries
            .iter()
            .find(|e| e.details.name == "app.example.test")
            .expect("child");
        assert!(
            repo.save_resource_link(0, "domain", child.id, "domain", root.id, "contains", "")
                .is_err()
        );
        assert!(
            repo.save_resource_link(0, "server", host, "domain", root.id, "owns", "")
                .is_err()
        );
        let mut bad_parent = root.details.clone();
        bad_parent.parent = child.details.name.clone();
        assert!(
            repo.save_inventory(root.id, 1, bad_parent, &root.hosts, None)
                .is_err()
        );
        let mut renamed = root.details.clone();
        renamed.name = "renamed.test".into();
        repo.save_inventory(root.id, 1, renamed, &root.hosts, None)?;
        assert_eq!(
            repo.inventory_entries()?
                .into_iter()
                .find(|e| e.id == child.id)
                .expect("child")
                .details
                .parent,
            "renamed.test"
        );
        let b = repo.businesses()?.remove(0);
        repo.save_business(b.id, "Renamed platform", "prod", "notes")?;
        assert!(
            repo.inventory_entries()?
                .iter()
                .all(|e| e.details.business == "Renamed platform")
        );
        reset_demo(&mut repo)?;
        assert_eq!(repo.inventory_entries()?.len(), 7);
        assert_eq!(repo.businesses()?.len(), 1);
        Ok(())
    }
    #[test]
    fn domains_align_to_their_hosts_without_overlapping_rows() -> Result<(), StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repo = Repository::in_memory()?;
        reset_demo(&mut repo)?;
        for link in repo.resource_links()? {
            repo.delete_resource_link(link.id)?;
        }
        let domains: Vec<_> = resources(&repo)?
            .into_iter()
            .filter(|r| r.kind == "domain")
            .collect();
        let servers: Vec<_> = resources(&repo)?
            .into_iter()
            .filter(|r| r.kind == "server")
            .collect();
        let pairs: Vec<_> = domains.iter().zip(servers.iter().rev()).collect();
        for (domain, server) in &pairs {
            repo.save_resource_link(
                0,
                "domain",
                domain.id,
                "server",
                server.id,
                "resolves_to",
                "",
            )?;
        }
        refresh(&w, &repo)?;
        let nodes: Vec<_> = w.get_topology_nodes().iter().collect();
        for (domain, server) in pairs {
            let domain = nodes
                .iter()
                .find(|n| n.kind == "domain" && i64::from(n.id) == domain.id)
                .expect("domain");
            let server = nodes
                .iter()
                .find(|n| n.kind == "server" && i64::from(n.id) == server.id)
                .expect("server");
            assert_eq!(domain.py, server.py, "DNS peers should share a row");
        }
        for kind in MAP_KINDS {
            let mut rows: Vec<_> = nodes
                .iter()
                .filter(|n| n.kind == kind)
                .map(|n| n.py as i32)
                .collect();
            rows.sort_unstable();
            assert!(rows.windows(2).all(|r| r[1] - r[0] >= NODE_ROW_STEP as i32));
        }
        Ok(())
    }
    #[test]
    fn hosting_groups_reserve_rows_without_pushing_services_past_other_servers()
    -> Result<(), StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repo = Repository::in_memory()?;
        reset_demo(&mut repo)?;
        let host = repo.server_records()?[0].id;
        for link in repo.resource_links()? {
            if link.relation_type == "hosted_on" {
                repo.delete_resource_link(link.id)?;
            }
        }
        let services: Vec<_> = repo
            .inventory_entries()?
            .into_iter()
            .filter(|e| e.kind == 0)
            .collect();
        for service in &services {
            repo.save_resource_link(0, "service", service.id, "server", host, "hosted_on", "")?;
        }
        refresh(&w, &repo)?;
        let nodes: Vec<_> = w.get_topology_nodes().iter().collect();
        let host_node = nodes
            .iter()
            .find(|n| n.kind == "server" && i64::from(n.id) == host)
            .expect("host");
        let mut rows: Vec<_> = nodes
            .iter()
            .filter(|n| n.kind == "service")
            .map(|n| n.py as i32)
            .collect();
        rows.sort_unstable();
        assert_eq!(rows.len(), services.len());
        assert_eq!(rows[0], host_node.py as i32);
        assert!(rows.windows(2).all(|r| r[1] - r[0] == NODE_ROW_STEP as i32));
        assert!(
            nodes
                .iter()
                .filter(|n| n.kind == "server" && i64::from(n.id) != host)
                .all(|n| n.py > *rows.last().expect("services") as f32)
        );
        Ok(())
    }
    #[test]
    fn topology_bridge_renders_filters_and_opens_nodes() -> Result<(), StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        let mut repository = Repository::in_memory()?;
        reset_demo(&mut repository)?;
        let repo = Rc::new(RefCell::new(repository));
        crate::operational::setup(&w, repo.clone());
        setup(&w, repo.clone());
        crate::workspace::setup(&w, repo.clone());
        let weak = w.as_weak();
        w.on_tab_selected(move |tab| {
            if let Some(w) = weak.upgrade() {
                w.set_active_tab(tab);
            }
        });
        w.invoke_topology_refresh();
        assert_eq!(w.get_topology_nodes().row_count(), 16);
        assert!(w.get_topology_edges().row_count() > 10);
        let nodes = w.get_topology_nodes();
        let mut endpoints = BTreeSet::new();
        for edge in w.get_topology_edges().iter() {
            if edge.caption == "hosts" {
                assert!(
                    edge.source_key.starts_with("server:")
                        && edge.target_key.starts_with("service:")
                );
                assert!(
                    edge.sx < edge.tx,
                    "hosting is read left-to-right without reversing saved semantics"
                );
            }
            for point in [(edge.sx, edge.sy), (edge.tx, edge.ty)] {
                assert!(
                    endpoints.insert((point.0.to_bits(), point.1.to_bits())),
                    "arrows must not share the same node port: {}",
                    edge.label
                );
            }
            let points = [
                (edge.sx, edge.sy),
                (edge.mx, edge.sy),
                (edge.mx, edge.route_y),
                (edge.mx2, edge.route_y),
                (edge.mx2, edge.ty),
                (edge.tx, edge.ty),
            ];
            for segment in points.windows(2) {
                let [(x1, y1), (x2, y2)] = [segment[0], segment[1]];
                for node in nodes.iter() {
                    let crosses = if y1 == y2 {
                        y1 > node.py
                            && y1 < node.py + if node.child_count > 0 { 90.0 } else { 66.0 }
                            && x1.min(x2) < node.px + 220.0
                            && x1.max(x2) > node.px
                    } else {
                        x1 > node.px
                            && x1 < node.px + 220.0
                            && y1.min(y2) < node.py + if node.child_count > 0 { 90.0 } else { 66.0 }
                            && y1.max(y2) > node.py
                    };
                    assert!(!crosses, "{} crosses node {}", edge.label, node.label);
                }
            }
        }

        w.set_topology_filter(1);
        w.invoke_topology_refresh();
        assert!(w.get_topology_nodes().row_count() < 16);
        let api = repo
            .borrow()
            .inventory_entries()?
            .into_iter()
            .find(|e| e.details.name == "Orders API")
            .expect("API");
        use i_slint_backend_testing::ElementHandle;
        w.window().set_size(slint::PhysicalSize::new(1400, 950));
        w.set_active_tab(7);
        w.show().expect("show graph");
        assert_eq!(
            w.get_topology_node_choices().row_count(),
            resources(&repo.borrow())?.len(),
            "search includes resources outside the selected business"
        );
        ElementHandle::find_by_accessible_label(&w, "Select service: Orders API")
            .next()
            .expect("API node")
            .invoke_accessible_default_action();
        assert_eq!(w.get_active_tab(), 7, "selection must stay on map");
        assert!(!w.get_inventory_editor_requested());
        ElementHandle::find_by_accessible_label(&w, "More options")
            .next()
            .expect("graph tools disclosure")
            .invoke_accessible_default_action();
        for label in ["Page down", "Page up", "Top"] {
            ElementHandle::find_by_accessible_label(&w, label)
                .next()
                .expect("navigation button")
                .invoke_accessible_default_action();
            assert_eq!(w.get_active_tab(), 7);
        }
        ElementHandle::find_by_accessible_label(&w, "View details")
            .next()
            .expect("explicit view action")
            .invoke_accessible_default_action();
        assert_eq!(
            w.get_active_tab(),
            7,
            "read-only context preserves the graph"
        );
        assert!(w.get_workspace_detail_open());
        assert_eq!(w.get_workspace_detail_key(), format!("service:{}", api.id));
        assert!(!w.get_inventory_editor_requested());
        w.invoke_workspace_edit(w.get_workspace_detail_key());
        assert_eq!(w.get_active_tab(), 4);
        assert_eq!(w.get_inventory_form().id, api.id as i32);
        assert!(w.get_inventory_editor_requested());
        w.invoke_business_select(0);
        w.set_business_name("Second business".into());
        w.invoke_business_save();
        assert_eq!(repo.borrow().businesses()?.len(), 2);
        w.invoke_business_hide();
        assert_eq!(repo.borrow().businesses()?.len(), 1);
        Ok(())
    }
}
