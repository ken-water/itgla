// Public content contracts: detect stale release facts, broken source links and misleading examples.
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import {fileURLToPath} from 'node:url';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const web=path.join(root,'website');
const read=name=>fs.readFileSync(path.join(web,name),'utf8');
const manifest=JSON.parse(read('release.json'));
const llms=read('llms.txt'),sitemap=read('sitemap.xml');
const sitemapUrls=[...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map(match=>match[1]);
for(const url of sitemapUrls){
 const route=new URL(url).pathname;
 const relative=route.slice(1)+(route.endsWith('/')?'index.html':'');
 const source=read(relative);
 assert.equal((source.match(/<h1(?:\s[^>]*)?>/g)||[]).length,1,relative+' sitemap H1');
 assert.ok(source.includes(`rel="canonical" href="${url}"`),relative+' sitemap canonical');
 assert.ok(!/<meta[^>]*name="robots"[^>]*content="[^"]*noindex/i.test(source),relative+' sitemap must not contain noindex pages');
 assert.ok(llms.includes(url),relative+' must be linked from llms');
 for(const match of source.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g))JSON.parse(match[1]);
}
assert.ok(llms.includes(`Current release: ${manifest.version}.`),'llms release must match the public manifest');
assert.ok(llms.includes('Metadata handover export is available now'));
assert.ok(llms.includes('Formal handover acceptance/sign-off'));
assert.ok(!/packaged handover reports.*planned/i.test(llms),'Do not mark the shipping metadata export as unavailable');
const pages=['getting-started.html','server-inventory.html','custom-server-fields.html','import-server-inventory.html','server-inventory-example.html','server-spreadsheet-alternative.html','local-first-server-inventory.html','guides.html','discover-assets.html','handover-guide.html','about.html','security.html'];
const titles=new Set();
for(const name of pages){
 const source=read(name),canonical=`https://itgla.com/${name}`;
 assert.equal((source.match(/<h1(?:\s[^>]*)?>/g)||[]).length,1,name+' must have one H1');
 const title=source.match(/<title>([^<]+)<\/title>/)?.[1];
 assert.ok(title&&!titles.has(title),name+' must have a unique title');titles.add(title);
 assert.ok(source.includes(`rel="canonical" href="${canonical}"`),name+' canonical');
 assert.ok(source.includes('name="description" content="'),name+' description');
 assert.ok(source.includes('Review scope and corrections'),name+' visible review context');
 assert.ok(sitemap.includes(canonical)&&llms.includes(canonical),name+' discovery in sitemap and llms');
 for(const match of source.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)){
  const schema=JSON.parse(match[1]);
  if(schema.dateModified)assert.equal(schema.dateModified,'2026-11-29',name+' schema/visible review date');
 }
 for(const match of source.matchAll(/(?:href|src)="(\/[^"?]*)/g)){
  const local=match[1].split('#')[0];
  if(local&&local!=='/')assert.ok(fs.existsSync(path.join(web,local)),name+' local destination '+local);
 }
}
assert.ok(!/exactly one[^<.]*IP Address[^.]*and one[^.]*Ports/i.test(read('import-server-inventory.html')),'Ports must remain optional');
assert.ok(read('import-server-inventory.html').includes('SSH service on port 22 for confirmation'));
assert.ok(!read('custom-server-fields.html').includes('Start with IP Address and Ports'));
assert.ok(!read('legal.html').includes('v0.2.0'));
const csv=read('assets/server-inventory-example.csv');
assert.equal(csv.trim().split('\n').length,4);
assert.ok(!csv.split('\n')[0].includes('Ports'),'Host example must not combine service ports');
for(const host of ['app-01','db-01','edge-01'])assert.ok(csv.includes(host)&&read('server-inventory-example.html').includes(host));
assert.ok(read('server-inventory-example.html').includes('Services: one row per actual port'));
console.log(`SEO content contracts passed: ${pages.length} guide/trust pages; release ${manifest.version}; current import, handover and entity boundaries.`);
