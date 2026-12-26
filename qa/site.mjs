// Teste de tela da página, com o Playwright. Roda no GitHub Actions (site.yml), que
// serve site/ em 127.0.0.1:4322. As fotos saem na pasta dada.
//
//   node qa/site.mjs fotos
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { chromium, firefox, webkit } from 'playwright';

const URL_BASE = 'http://127.0.0.1:4322/';
const SIZES = [[320, 640], [375, 812], [768, 1024], [1024, 768], [1440, 900], [1920, 1080]];
const THEMES = ['dark', 'light'];
const SECOND_WINDOW_CLICK = 12;
const folder = process.argv[2] ?? 'fotos';
const axe = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const session = JSON.parse(readFileSync(new URL('../site/data/sessao.json', import.meta.url), 'utf8'));
const failures = [];
mkdirSync(folder, { recursive: true });

async function check(name, test) {
  try {
    await test();
    console.log(`ok   ${name}`);
  } catch (error) {
    failures.push(name);
    console.log(`FALHA ${name}\n     ${String(error.message).replace(/\n/g, '\n     ')}`);
  }
}

async function open(browser, options, path = '') {
  const context = await browser.newContext(options);
  const page = await context.newPage();
  page.problems = [];
  page.on('console', (message) => message.type() === 'error' && page.problems.push(message.text()));
  page.on('pageerror', (error) => page.problems.push(error.message));
  await page.goto(URL_BASE + path);
  // Sem JavaScript na página, o Firefox nunca responde a esta espera.
  if (options.javaScriptEnabled !== false) await page.evaluate(() => document.fonts.ready.then(() => true));
  return page;
}

const measure = () => {
  const root = document.documentElement;
  const isSeen = (element) => element.checkVisibility() && !element.closest('.status, .skip, svg') && !(element.closest('thead') && getComputedStyle(element.closest('thead')).position === 'absolute');
  const name = (element) => `${element.tagName}.${element.className} "${element.textContent.trim().slice(0, 40)}"`;
  const all = [...document.body.querySelectorAll('*')].filter(isSeen);
  return {
    overflow: root.scrollWidth - root.clientWidth,
    clipped: all.filter((element) => element.clientWidth && element.scrollWidth > element.clientWidth + 1).map(name),
    small: all.filter((element) => element.matches('button, nav a, header a')).filter((element) => {
      const box = element.getBoundingClientRect();
      return box.width < 44 || box.height < 44;
    }).map((element) => `${name(element)} ${element.getBoundingClientRect().width}x${element.getBoundingClientRect().height}`),
    tiny: all.filter((element) => element.childElementCount === 0 && element.textContent.trim() && parseFloat(getComputedStyle(element).fontSize) < 14).map(name),
    title: document.querySelector('h1').getClientRects().length,
    stageBottom: document.querySelector('.stage').getBoundingClientRect().bottom,
  };
};

async function layout(browser, kind, [width, height], theme) {
  const name = `${kind}-${width}-${theme}`;
  const page = await open(browser, { viewport: { width, height }, colorScheme: theme });
  await check(name, async () => {
    await page.waitForSelector('.live');
    await page.locator('.call').nth(SECOND_WINDOW_CLICK).evaluate((button) => button.click());
    await page.waitForTimeout(1600);
    if (kind === 'chromium') await page.screenshot({ path: `${folder}/dobra-${name}.png` });
    await page.evaluate(async () => {
      for (const image of document.images) image.loading = 'eager';
      await Promise.all([...document.images].map((image) => image.decode()));
    });
    await page.screenshot({ path: `${folder}/inteira-${name}.png`, fullPage: true });
    const found = await page.evaluate(measure);
    assert.equal(found.overflow, 0, `rolagem lateral de ${found.overflow} px`);
    assert.deepEqual(found.clipped, [], 'texto cortado');
    assert.deepEqual(found.small, [], 'alvo menor que 44 px');
    assert.deepEqual(found.tiny, [], 'texto menor que 14 px');
    assert.ok(found.stageBottom <= height, `o palco acaba em ${found.stageBottom}, depois da primeira dobra`);
    assert.deepEqual(page.problems, [], 'erro no console');
    await page.evaluate(axe);
    const violations = await page.evaluate(() => axe.run({ runOnly: ['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa'] }).then((result) => result.violations.map((rule) => `${rule.id}: ${rule.nodes.map((node) => `${node.target} ${node.any[0]?.message ?? ''}`).join('; ')}`)));
    assert.deepEqual(violations, [], 'acessibilidade');
  });
  await page.context().close();
}

const labels = (page) => page.locator('.main > .label text').allTextContents();

async function behavior(browser, kind) {
  const viewport = { width: 1440, height: 900 };
  const page = await open(browser, { viewport });

  await check(`${kind}: a sessão toda termina no estado que a última árvore mostra`, async () => {
    await page.waitForFunction(() => document.querySelector('[data-action=toggle]').textContent === 'Repetir', null, { timeout: 60_000 });
    const tree = session.calls.at(-1).text;
    for (const label of (await labels(page)).filter((text) => text.trim() !== 'mods:')) {
      assert.ok(tree.includes(`static_text "${label}"`), `"${label}" não está na árvore gravada`);
    }
    assert.ok(tree.includes(`text_field "Nome" = ${await page.locator('.main .field text').textContent()} `));
    assert.deepEqual(page.problems, []);
  });

  await check(`${kind}: clicar numa chamada leva o cursor ao passo dela`, async () => {
    const [x, y] = session.calls[2].text.match(/em (\d+),(\d+)/).slice(1).map(Number);
    await page.locator('.call').nth(2).click();
    assert.equal(await page.locator('[aria-current=step] b').textContent(), 'click');
    await page.waitForTimeout(1000);
    const transform = await page.locator('.camera > .cursor').evaluate((cursor) => cursor.style.transform);
    assert.equal(transform.replaceAll(' ', ''), `translate(${40 + x}px,${40 + y}px)`);
    assert.ok((await labels(page)).includes('Contagem: 1'));
  });

  await check(`${kind}: continuar, pausar, voltar e avançar`, async () => {
    const toggle = page.locator('[data-action=toggle]');
    const current = () => page.locator('.calls li').evaluateAll((rows) => rows.findIndex((row) => row.classList.contains('active')));
    assert.equal(await toggle.textContent(), 'Continuar');
    await toggle.click();
    await toggle.click();
    assert.equal(await toggle.textContent(), 'Continuar');
    const paused = await current();
    await page.waitForTimeout(2500);
    assert.equal(await current(), paused, 'andou depois da pausa');
    await page.locator('[data-action=forward]').click();
    assert.equal(await current(), paused + 1);
    await page.locator('[data-action=back]').click();
    assert.equal(await current(), paused);
  });

  await check(`${kind}: foco visível em tudo que o Tab alcança`, async () => {
    await page.reload();
    await page.waitForSelector('.live');
    const reached = new Set();
    const key = kind === 'webkit' ? 'Alt+Tab' : 'Tab';
    for (let step = 0; step < 90; step += 1) {
      await page.keyboard.press(key);
      const focused = await page.evaluate(() => {
        const element = document.activeElement;
        if (element === document.body) return null;
        const style = getComputedStyle(element);
        element.dataset.order ??= String(document.querySelectorAll('[data-order]').length);
        return { order: element.dataset.order, tag: `${element.tagName}.${element.className}`, isMarked: (style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) >= 2) || element.tagName === 'VIDEO' };
      });
      if (!focused) break;
      assert.ok(focused.isMarked, `${focused.tag} sem foco visível`);
      reached.add(focused.order);
    }
    const expected = await page.locator('a, button').filter({ visible: true }).count();
    assert.ok(reached.size >= expected, `o Tab alcançou ${reached.size} de ${expected}`);
  });

  await check(`${kind}: copiar diz o que fez`, async () => {
    const button = page.locator('[data-copy]').nth(1);
    await button.click();
    await page.waitForFunction((element) => element.textContent !== 'Copiar', await button.elementHandle());
    assert.match(await button.textContent(), /^(Copiado|Selecionado)$/);
  });
  await page.context().close();

  for (const width of [375, 1440]) {
    await check(`${kind}-${width}: movimento reduzido mostra o fim, sem animação`, async () => {
      const still = await open(browser, { viewport: { ...viewport, width }, reducedMotion: 'reduce' });
      await still.waitForSelector('.live');
      assert.equal(await still.evaluate(() => document.getAnimations().length), 0);
      assert.ok((await labels(still)).includes('Contagem: 3'));
      assert.equal(await still.locator('.reply').filter({ visible: true }).count(), session.calls.length);
      await still.locator('.call').nth(2).click();
      assert.equal(await still.evaluate(() => document.getAnimations().length), 0);
      await still.screenshot({ path: `${folder}/reduzido-${kind}-${width}.png`, fullPage: width === 375 });
      await still.context().close();
    });
    await check(`${kind}-${width}: sem JavaScript fica o desenho parado e a lista`, async () => {
      const plain = await open(browser, { viewport: { ...viewport, width }, javaScriptEnabled: false });
      assert.equal(await plain.locator('.calls li').filter({ visible: true }).count(), session.calls.length);
      assert.equal(await plain.locator('.reply').filter({ visible: true }).count(), session.calls.length);
      assert.ok(await plain.locator('.stage .main').isVisible());
      assert.equal(await plain.locator('.controls, [data-copy]').filter({ visible: true }).count(), 0);
      await plain.screenshot({ path: `${folder}/sem-js-${kind}-${width}.png`, fullPage: width === 375 });
      await plain.context().close();
    });
  }
}

for (const [kind, type] of Object.entries({ chromium, firefox, webkit })) {
  const browser = await type.launch();
  for (const size of SIZES) for (const theme of THEMES) await layout(browser, kind, size, theme);
  await behavior(browser, kind);
  await browser.close();
}
console.log(failures.length ? `\n${failures.length} falhas:\n${failures.join('\n')}` : '\ntudo passou');
process.exit(failures.length ? 1 : 0);
