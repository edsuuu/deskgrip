// Põe em site/index.html o palco parado, a lista de chamadas e o trecho do registro,
// a partir da sessão gravada em site/data/.
//
//   node qa/palco.mjs              reescreve os três trechos
//   node qa/palco.mjs --conferir   só confere se a página está em dia com a sessão
import { readFileSync, writeFileSync } from 'node:fs';

const PAGE = new URL('../site/index.html', import.meta.url);
const { calls } = JSON.parse(readFileSync(new URL('../site/data/sessao.json', import.meta.url), 'utf8'));
const NODE = /^\s*(\w+) "(.*?)"(?: = (.*?))?(?: \[(.*?)\])? @(-?\d+),(-?\d+) (\d+)x(\d+)$/;
const MAIN = 'deskgrip Fixture';
const SECOND = 'Fixture 2';
const TITLE_BAR = 32;
const RETURNED = { x: 700, y: 288, scale: 300 / 640 };

const escape = (text) => String(text).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function nodes(tree) {
  return tree.split('\n').map((line) => line.match(NODE)).filter(Boolean).map((found) => {
    const [, role, name, value = '', states = '', ...box] = found;
    const [x, y, width, height] = box.map(Number);
    return { role, name, value, states, x, y, width, height };
  });
}

function areaOf(window) {
  const reply = calls.find((call) => call.tool === 'screen' && call.args.window === window).text;
  const [x, y, width, height] = reply.match(/desktop (-?\d+),(-?\d+) (\d+)x(\d+)/).slice(1).map(Number);
  return { x, y, width, height };
}

const trees = calls.filter((call) => call.tool === 'tree').map((call) => nodes(call.text));
const [first, last] = [trees[0], trees.at(-1)];
const isItem = (node) => node.name.startsWith('Item ');
const kept = last.find((node) => isItem(node) && first.some((other) => other.name === node.name));
const scrolled = first.find((node) => node.name === kept.name).y - kept.y;

function control({ role, name, value, states, x, y, width, height }) {
  const middle = y + height / 2;
  const label = (text, at, anchor = 'start') => `<text x="${at}" y="${middle}" text-anchor="${anchor}">${escape(text)}</text>`;
  const box = `<rect class="box" x="${x}" y="${y}" width="${width}" height="${height}"/>`;
  const key = escape(name.split(':')[0]);
  if (role === 'button') {
    const text = name.startsWith('Alvo') ? '' : label(name, x + width / 2, 'middle');
    return `<g class="button${states.includes('disabled') ? ' disabled' : ''}" data-key="${key}">${box}${text}</g>`;
  }
  if (role === 'text_field') return `<g class="field" data-key="${key}">${box}${label(value, x + 8)}</g>`;
  if (role === 'check_box') {
    return `<g class="check${states.includes('checked') ? ' checked' : ''}" data-key="${key}">${box}<rect class="mark" x="${x}" y="${middle - 8}" width="16" height="16"/><path class="tick" d="M${x + 3} ${middle}l4 4 6-8"/>${label(name, x + 24)}</g>`;
  }
  if (role === 'slider') {
    const travel = width - 14;
    return `<g class="slider" data-key="${key}" data-travel="${travel}">${box}<path d="M${x} ${middle}h${width}"/><rect class="knob" x="${x}" y="${middle - 9}" width="14" height="18" style="transform:translateX(${(travel * Number(value)) / 100}px)"/></g>`;
  }
  return `<g class="label" data-key="${key}">${box}${label(name, x)}</g>`;
}

function mainWindow() {
  const { width, height } = areaOf(MAIN);
  const list = first.find((node) => node.role === 'scroll_bar');
  const left = first.find(isItem).x;
  const items = new Map([...last.map((node) => ({ ...node, y: node.y + scrolled })), ...first].filter(isItem).map((node) => [node.name, { ...node, height: 20 }]));
  const controls = last.filter((node) => !isItem(node) && !['window', 'group', 'scroll_bar'].includes(node.role));
  return [
    frame(MAIN, width, height),
    ...controls.map(control),
    `<g clip-path="url(#lista)"><g class="items" style="transform:translateY(${-scrolled}px)" data-scrolled="${scrolled}">`,
    ...[...items.values()].map(control),
    `</g></g><clipPath id="lista"><rect x="${left - 2}" y="${list.y}" width="${list.x - left}" height="${list.height}"/></clipPath>`,
    `<path class="rail" d="M${list.x + 5} ${list.y}v${list.height}"/>`,
  ].join('\n');
}

function frame(title, width, height) {
  return `<rect class="frame" width="${width}" height="${height}"/><path d="M0 ${TITLE_BAR}h${width}"/><path class="close" d="M12 11l10 10M22 11l-10 10"/><text class="title" x="36" y="${TITLE_BAR / 2}">${title}</text>`;
}

function stage() {
  const main = areaOf(MAIN);
  const second = areaOf(SECOND);
  const inside = mainWindow();
  const tip = calls.findLast((call) => call.tool === 'batch').text.match(/ponteiro em (\d+),(\d+)/).slice(1).map(Number);
  const cursor = (x, y) => `<g class="cursor" style="transform:translate(${x}px,${y}px)"><use href="#seta"/></g>`;
  const view = 24;
  return [
    `<g class="window main" style="transform:translate(${main.x}px,${main.y}px)">\n${inside}\n</g>`,
    `<g class="returned" style="transform:translate(${RETURNED.x}px,${RETURNED.y}px)">`,
    `<rect class="frame" width="300" height="${view + main.height * RETURNED.scale}"/><path d="M0 ${view}h300"/><text class="title" x="10" y="${view / 2}">a imagem que volta</text>`,
    `<g class="picture small" style="transform:translateY(${view}px) scale(${RETURNED.scale})">`,
    inside.replace(/<clipPath.*?<\/clipPath>/, ''),
    cursor(...tip),
    '</g></g>',
    `<g class="window second" style="transform:translate(${second.x}px,${second.y}px)">${frame(SECOND, second.width, second.height)}<text x="8" y="${TITLE_BAR + 16}">Segunda</text></g>`,
    '<path class="trail" pathLength="1" d=""/><circle class="pulse" r="16"/>',
    cursor(main.x + tip[0], main.y + tip[1]),
  ].join('\n');
}

function shown(value) {
  if (Array.isArray(value)) return `${value.length} chamadas`;
  return value.target ?? value;
}

function list() {
  return calls.map(({ tool, args, text, ms }) => {
    const pairs = Object.entries(args).map(([name, value]) => `<i>${name}</i> ${escape(shown(value))}`).join(' ');
    const lines = tool === 'tree' ? [`${text.split('\n')[0]} · ${nodes(text).length} elementos`] : text.split('\n');
    const reply = lines.map((line) => `<span>${escape(line)}</span>`).join('');
    return `<li><span class="call"><b>${tool}</b> ${pairs}</span><span class="reply">${reply}<span>${ms} ms</span></span></li>`;
  }).join('\n');
}

function log() {
  const lines = readFileSync(new URL('../site/data/registro.jsonl', import.meta.url), 'utf8').trim().split('\n');
  return [3, 8, 11].map((index) => `<span>${escape(lines[index]).replaceAll(',', ',<wbr>')}</span>`).join('');
}

const page = readFileSync(PAGE, 'utf8');
const written = Object.entries({ palco: `\n${stage()}\n`, chamadas: `\n${list()}\n`, registro: log() }).reduce((html, [name, content]) => {
  const [open, close] = [`<!-- ${name} -->`, `<!-- /${name} -->`];
  const [start, end] = [html.indexOf(open), html.indexOf(close)];
  if (start < 0 || end < 0) throw new Error(`faltam as marcas de ${name} em site/index.html`);
  return `${html.slice(0, start + open.length)}${content}${html.slice(end)}`;
}, page);

if (process.argv.includes('--conferir')) {
  if (written !== page) {
    console.error('site/index.html não bate com site/data/sessao.json; rode node qa/palco.mjs');
    process.exit(1);
  }
  console.log('palco, lista e registro em dia com a sessão');
} else {
  writeFileSync(PAGE, written);
  console.log(`${calls.length} chamadas desenhadas`);
}
