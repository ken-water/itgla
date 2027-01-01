const { test, expect } = require('@playwright/test');
const fs = require('node:fs');
const path = require('node:path');

// Audit the rendered cascade, including alpha compositing and hover states.
async function contrastFailures(page) {
  return page.evaluate(() => {
    const parse = value => (value.match(/[\d.]+/g) || []).map(Number);
    const over = (front, back) => {
      const alpha = front[3] ?? 1;
      return [0, 1, 2].map(i => front[i] * alpha + back[i] * (1 - alpha)).concat(1);
    };
    const background = element => {
      const chain = [];
      for (let node = element; node; node = node.parentElement) chain.push(node);
      return chain.reverse().reduce((color, node) => over(parse(getComputedStyle(node).backgroundColor), color), [255, 255, 255, 1]);
    };
    const luminance = color => {
      const values = color.slice(0, 3).map(v => {
        v /= 255;
        return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4;
      });
      return values[0] * .2126 + values[1] * .7152 + values[2] * .0722;
    };
    const failures = [];
    const check = (element, text, pseudo) => {
      if (!text.trim() || !element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return;
      if (element.closest('[aria-hidden="true"],.visually-hidden,.sr-only,.feedback-honeypot')) return;
      const style = getComputedStyle(element, pseudo);
      const bg = background(element);
      const foreground = over(parse(style.color), bg);
      const a = luminance(foreground), b = luminance(bg);
      const ratio = (Math.max(a, b) + .05) / (Math.min(a, b) + .05);
      const size = parseFloat(style.fontSize), weight = parseFloat(style.fontWeight);
      const threshold = size >= 24 || (size >= 18.667 && weight >= 700) ? 3 : 4.5;
      if (ratio + .01 < threshold) failures.push({ tag: element.tagName, class: element.className, text: text.trim().slice(0, 90), color: style.color, background: bg, ratio, threshold });
    };
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      if (!node.parentElement.closest('script,style,option')) check(node.parentElement, node.textContent);
    }
    document.querySelectorAll('input[placeholder],textarea[placeholder]').forEach(el => {
      if (!el.value) check(el, el.placeholder, '::placeholder');
    });
    return failures;
  });
}

const pages = fs.readdirSync(path.join(__dirname, '..')).filter(name => name.endsWith('.html'));
for (const language of ['en', 'de', 'fr']) {
  test(`${language} website rendered text stays readable on actual backgrounds`, async ({ page }) => {
    test.setTimeout(120000);
    for (const file of pages) {
      await page.goto(`/${language === 'en' ? '' : language + '/'}${file}`);
      await page.waitForLoadState('networkidle');
      await page.locator('details').evaluateAll(elements => elements.forEach(el => el.open = true));
      await expect.poll(() => contrastFailures(page), { message: `${language}/${file} contrast` }).toEqual([]);
    }
    await page.goto(`/${language === 'en' ? '' : language + '/'}`);
    for (const selector of ['.download-band .button-light', '.download-band .button-outline', '.site-nav a', '.home-link']) {
      await page.locator(selector).first().hover();
      expect(await contrastFailures(page), selector + ' hover').toEqual([]);
    }
  });
}

test('dark download section keeps readable text at desktop and mobile widths', async ({ page }) => {
  for (const width of [320, 390, 768, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto('/');
    await page.locator('.download-band').scrollIntoViewIfNeeded();
    expect(await contrastFailures(page)).toEqual([]);
    await expect(page.locator('.download-band h2')).toHaveCSS('color', 'rgb(237, 245, 241)');
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    expect(await page.locator('.site-header').evaluate(el => el.getBoundingClientRect().top)).toBe(0);
  }
});
