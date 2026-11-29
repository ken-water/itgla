const {test,expect}=require('@playwright/test');
const paths=['/guides.html','/discover-assets.html','/handover-guide.html','/about.html','/security.html','/server-inventory-example.html'];
for(const width of [390,768,1440]){
 test(`task guides are readable and linked at ${width}px`,async({page,request})=>{
  await page.setViewportSize({width,height:900});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  for(const path of paths){
   const response=await page.goto(path);expect(response.status()).toBe(200);
   await expect(page.locator('h1')).toHaveCount(1);
   await expect(page.locator('main')).toBeVisible();
   await expect(page.locator('.guide-review')).toContainText('0.6.6');
   await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href','https://itgla.com'+path);
   expect(await page.evaluate(()=>document.documentElement.scrollWidth-innerWidth),path+' page overflow').toBeLessThanOrEqual(0);
   const hrefs=await page.locator('main a[href^="/"]').evaluateAll(nodes=>[...new Set(nodes.map(n=>n.getAttribute('href').split('#')[0]).filter(Boolean))]);
   for(const href of hrefs)expect((await request.get(href)).ok(),path+' -> '+href).toBeTruthy();
   const schemas=await page.locator('script[type="application/ld+json"]').allTextContents();
   expect(schemas.length).toBeGreaterThan(0);for(const text of schemas)expect(JSON.parse(text)['@type']).toBeTruthy();
  }
  expect(errors).toEqual([]);
 });
}
test('handover and discovery have concrete boundaries in HTML',async({page})=>{
 await page.goto('/handover-guide.html');
 await expect(page.locator('main')).toContainText('It is available now');
 await expect(page.locator('main')).toContainText('credential fields');
 await expect(page.locator('main')).toContainText('Save reviewed document');
 await expect(page.locator('main')).toContainText('Formal acceptance');
 await page.goto('/discover-assets.html');
 await expect(page.locator('main')).toContainText('cannot reveal every subdomain');
 await expect(page.locator('main')).toContainText('does not automatically sign in');
});
test('host and service example keeps ports separate',async({page,request})=>{
 await page.goto('/server-inventory-example.html');
 const tables=page.locator('table');await expect(tables).toHaveCount(2);
 expect(await tables.nth(0).locator('th').allTextContents()).not.toContain('Ports');
 await expect(tables.nth(1)).toContainText('5432');
 const csv=await(await request.get('/assets/server-inventory-example.csv')).text();
 expect(csv.split('\n')[0]).not.toContain('Ports');
});
