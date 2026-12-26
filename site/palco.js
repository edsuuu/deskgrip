const WIDE = 1040;
const NARROW = 700;
const SMALLEST_SCALE = 0.9;
const TRAVEL = 420;
const PULSE = 160;
const REST = 900;
const BETWEEN = 260;
const KEYSTROKE = 90;
const EASE = 'cubic-bezier(.2,.8,.2,1)';
const RETURNED = { width: 300, top: 288, bar: 24 };
const OPENED_AT = { x: 760, y: 120 };

const numbers = (text, pattern) => (text.match(pattern) ?? []).slice(1).map(Number);
const pause = (time) => new Promise((resolve) => setTimeout(resolve, time));

class Stage {
  constructor(scene, calls) {
    this.scene = scene;
    this.calls = calls;
    this.stage = scene.querySelector('.stage');
    this.main = this.stage.querySelector('.main');
    this.second = this.stage.querySelector('.second');
    this.picture = this.stage.querySelector('.picture');
    this.camera = this.stage.querySelector('.camera');
    this.cursor = this.stage.querySelector('.camera > .cursor');
    this.trail = this.stage.querySelector('.trail');
    this.pulse = this.stage.querySelector('.pulse');
    this.list = scene.querySelector('.calls ol');
    this.rows = [...this.list.children];
    this.toggle = scene.querySelector('[data-action=toggle]');
    this.reduced = matchMedia('(prefers-reduced-motion: reduce)');
    this.turn = 0;
    this.playing = false;
    this.scrolled = Number(this.main.querySelector('.items').dataset.scrolled);
    const last = calls.findLast((call) => call.tool === 'tree').text;
    [this.volume] = numbers(last, /"volume: (\d+)"/);
    this.top = last.match(/"topo: (.*?)"/)[1];
    this.states = this.remember();
    this.listen();
  }

  remember() {
    let state = { count: 0, name: '', accepted: false, volume: 0, top: 'Item 1', scrolled: 0, arrived: false, second: null, view: { x: 0, y: 0 }, window: 'main', cursor: { x: 560, y: 330 } };
    const states = [state];
    for (const call of this.calls) {
      for (const action of this.actions(call)) state = this.apply(state, action);
      states.push(state);
    }
    return states;
  }

  actions(call) {
    if (call.tool !== 'batch') return [call];
    const lines = call.text.split('\n');
    return call.args.actions.map((action, index) => ({ ...action, text: lines[index] }));
  }

  apply(before, { tool, args, text }) {
    const state = { ...before };
    const at = ([x, y]) => ({ x: state.view.x + x, y: state.view.y + y });
    const target = args.target?.match(/name='(.+?)'/)?.[1];
    const place = numbers(text, /em (\d+),(\d+)/);
    if (place.length) state.cursor = at(place);
    if (tool === 'screen') {
      const [x, y] = numbers(text, /desktop (-?\d+),(-?\d+)/);
      state.view = { x, y };
      state.window = args.window === 'Fixture 2' ? 'second' : 'main';
    }
    if (tool === 'click' && target === 'Somar') state.count += 1;
    if (tool === 'click' && target === 'Aceito') state.accepted = !state.accepted;
    if (tool === 'click' && target === 'Segunda janela') state.second = OPENED_AT;
    if (tool === 'type') state.name = args.text;
    if (tool === 'element') state.name = args.value;
    if (tool === 'wait') state.arrived = true;
    if (tool === 'windows' && args.action === 'move') state.second = at([args.x, args.y]);
    if (tool === 'scroll') Object.assign(state, { scrolled: this.scrolled, top: this.top });
    if (tool === 'drag') {
      const [fromX, fromY, toX, toY] = numbers(text, /de (\d+),(\d+) a (\d+),(\d+)/);
      Object.assign(state, { from: at([fromX, fromY]), cursor: at([toX, toY]), volume: this.volume });
    }
    return state;
  }

  draw(state) {
    const part = (key) => this.main.querySelector(`[data-key="${key}"]`);
    const write = (key, text) => { part(key).querySelector('text').textContent = text; };
    write('Contagem', `Contagem: ${state.count}`);
    write('Nome', state.name);
    write('eco', `eco: ${state.name}`);
    write('volume', `volume: ${state.volume}`);
    write('topo', `topo: ${state.top}`);
    part('Aceito').classList.toggle('checked', state.accepted);
    part('Cheguei').classList.toggle('away', !state.arrived);
    const slider = part('Volume');
    slider.querySelector('.knob').style.transform = `translateX(${(slider.dataset.travel * state.volume) / 100}px)`;
    this.main.querySelector('.items').style.transform = `translateY(${-state.scrolled}px)`;
    this.second.classList.toggle('away', !state.second);
    const { x, y } = state.second ?? OPENED_AT;
    this.second.style.transform = `translate(${x}px,${y}px)`;
  }

  place({ x, y }) {
    this.cursor.style.transform = `translate(${x}px,${y}px)`;
    this.point = { x, y };
    this.frame();
  }

  frame() {
    const { clientWidth, clientHeight } = this.stage;
    if (!clientWidth) return;
    const width = clientWidth < NARROW ? Math.min(WIDE, clientWidth / SMALLEST_SCALE) : WIDE;
    const height = (width * clientHeight) / clientWidth;
    const within = (value, size, limit) => Math.max(0, Math.min(limit - size, value - size / 2));
    const x = width < WIDE ? within(this.point.x, width, WIDE) : 0;
    const top = width < WIDE ? within(this.point.y, height, 592) : 0;
    const captionEnd = RETURNED.top + RETURNED.bar;
    const cutsCaption = top + height > RETURNED.top && top + height < captionEnd;
    const y = cutsCaption ? captionEnd - height : top;
    this.stage.setAttribute('viewBox', `0 0 ${width} ${height}`);
    this.camera.style.transform = `translate(${-x}px,${-y}px)`;
  }

  returnImage(state) {
    const shown = state.window === 'second' ? this.second : this.main;
    const copy = shown.cloneNode(true);
    copy.removeAttribute('style');
    copy.classList.remove('acting', 'reading');
    copy.querySelector('clipPath')?.remove();
    const cursor = this.cursor.cloneNode(true);
    cursor.style.transform = `translate(${state.cursor.x - state.view.x}px,${state.cursor.y - state.view.y}px)`;
    const scale = RETURNED.width / Number(shown.querySelector('.frame').getAttribute('width'));
    this.picture.classList.toggle('small', shown === this.main);
    this.picture.style.transform = `translateY(${RETURNED.bar}px) scale(${scale})`;
    this.picture.replaceChildren(...copy.childNodes, cursor);
  }

  mark(index) {
    this.index = index;
    this.rows.forEach((row, position) => {
      const isActive = position === index;
      row.classList.toggle('active', isActive);
      row.firstElementChild.toggleAttribute('aria-current', isActive);
      if (isActive) row.firstElementChild.setAttribute('aria-current', 'step');
    });
    const row = this.rows[index];
    const centered = row.offsetTop - (this.list.clientHeight - row.offsetHeight) / 2;
    const first = this.rows.find((other) => other.offsetTop >= centered) ?? row;
    this.list.scrollTop = first.offsetTop - this.rows[0].offsetTop;
  }

  clear() {
    this.stage.getAnimations({ subtree: true }).filter((animation) => !animation.transitionProperty).forEach((animation) => animation.cancel());
    for (const window of [this.main, this.second]) window.classList.remove('acting', 'reading');
    this.trail.style.opacity = 0;
    this.pulse.style.opacity = 0;
  }

  async travel(to) {
    const from = this.point;
    const [dx, dy] = [to.x - from.x, to.y - from.y];
    const length = Math.hypot(dx, dy);
    if (length < 1) return;
    const bend = Math.max(24, length * 0.12) / length;
    const middle = { x: from.x + dx / 2 - dy * bend, y: from.y + dy / 2 + dx * bend };
    const steps = Array.from({ length: 13 }, (_, step) => step / 12);
    const curve = (axis, step) => (1 - step) ** 2 * from[axis] + 2 * step * (1 - step) * middle[axis] + step ** 2 * to[axis];
    this.trail.setAttribute('d', `M${from.x} ${from.y}Q${middle.x} ${middle.y} ${to.x} ${to.y}`);
    this.trail.style.opacity = 0.7;
    this.place(to);
    const timing = { duration: TRAVEL, easing: EASE };
    this.trail.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }], timing);
    const walk = this.cursor.animate(steps.map((step) => ({ transform: `translate(${curve('x', step)}px,${curve('y', step)}px)` })), timing);
    await walk.finished.catch(() => {});
  }

  press({ x, y }) {
    this.pulse.setAttribute('cx', x);
    this.pulse.setAttribute('cy', y);
    this.pulse.style.opacity = 1;
    if (!this.reduced.matches) this.pulse.animate([{ r: '4px', opacity: 0 }, { r: '16px', opacity: 1 }], PULSE);
  }

  settle(index) {
    this.turn += 1;
    this.clear();
    this.mark(index);
    const state = this.states[index + 1];
    this.draw(state);
    this.place(state.cursor);
    if (this.calls[index].tool === 'click') this.press(state.cursor);
    this.returnImage(state);
  }

  async run(index) {
    if (this.reduced.matches) return this.settle(index);
    this.turn += 1;
    const turn = this.turn;
    this.clear();
    this.mark(index);
    let state = this.states[index];
    this.draw(state);
    this.place(state.cursor);
    const actions = this.actions(this.calls[index]);
    for (const action of actions) {
      const next = this.apply(state, action);
      await this.act(state, next, action);
      if (turn !== this.turn) return;
      state = next;
      if (actions.length > 1) await pause(BETWEEN);
      if (turn !== this.turn) return;
    }
    if (this.calls[index].image) this.returnImage(state);
    await pause(REST);
    if (turn !== this.turn) return;
    for (const window of [this.main, this.second]) window.classList.remove('acting', 'reading');
    if (!this.playing) return;
    if (index + 1 < this.calls.length) return this.run(index + 1);
    this.setPlaying(false);
  }

  async act(before, next, action) {
    const turn = this.turn;
    if (['screen', 'tree'].includes(action.tool)) {
      const window = next.window === 'second' ? this.second : this.main;
      window.classList.add(action.tool === 'tree' ? 'reading' : 'acting');
      return pause(TRAVEL);
    }
    if (action.tool === 'drag') {
      await this.travel(next.from);
      if (turn !== this.turn) return;
      this.press(next.from);
    }
    if (action.tool === 'type') {
      for (let size = 1; size < action.args.text.length; size += 1) {
        this.draw({ ...before, name: action.args.text.slice(0, size) });
        await pause(KEYSTROKE);
        if (turn !== this.turn) return;
      }
    }
    if (action.tool === 'drag') this.draw(next);
    await this.travel(next.cursor);
    if (turn !== this.turn) return;
    if (action.tool === 'click') this.press(next.cursor);
    this.draw(next);
    if (action.tool === 'windows') await pause(TRAVEL);
  }

  setPlaying(isPlaying) {
    this.playing = isPlaying;
    const isOver = this.index === this.calls.length - 1;
    this.toggle.textContent = isPlaying ? 'Pausar' : isOver ? 'Repetir' : 'Continuar';
  }

  start(index) {
    this.index = index;
    this.setPlaying(true);
    this.run(index);
  }

  stop() {
    if (!this.playing) return;
    this.settle(this.index);
    this.setPlaying(false);
  }

  jump(index) {
    this.index = index;
    this.setPlaying(false);
    this.run(index);
  }

  listen() {
    this.rows.forEach((row, index) => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'call';
      button.append(...row.firstElementChild.childNodes);
      button.addEventListener('click', () => this.jump(index));
      row.firstElementChild.replaceWith(button);
    });
    this.toggle.addEventListener('click', () => {
      if (this.playing) return this.stop();
      this.start(this.index === this.calls.length - 1 ? 0 : this.index + 1);
    });
    this.scene.querySelector('[data-action=back]').addEventListener('click', () => this.jump(Math.max(0, this.index - 1)));
    this.scene.querySelector('[data-action=forward]').addEventListener('click', () => this.jump(Math.min(this.calls.length - 1, this.index + 1)));
    document.addEventListener('visibilitychange', () => document.hidden && this.stop());
    new IntersectionObserver(([entry]) => entry.isIntersecting || this.stop()).observe(this.stage);
    new ResizeObserver(() => this.point && this.frame()).observe(this.stage);
    this.reduced.addEventListener('change', () => this.reduced.matches && this.finish());
  }

  finish() {
    this.settle(this.calls.length - 1);
    this.setPlaying(false);
    this.toggle.hidden = true;
  }

  open() {
    this.list.removeAttribute('tabindex');
    this.scene.classList.add('live');
    this.scene.querySelector('.controls').hidden = false;
    if (this.reduced.matches) return this.finish();
    this.start(0);
  }
}

function enableCopy() {
  const status = document.querySelector('.status');
  for (const button of document.querySelectorAll('[data-copy]')) {
    button.hidden = false;
    button.addEventListener('click', async () => {
      const code = button.parentElement.querySelector('code');
      const isCopied = await navigator.clipboard.writeText(code.textContent).then(() => true, () => false);
      if (!isCopied) getSelection().selectAllChildren(code);
      button.textContent = isCopied ? 'Copiado' : 'Selecionado';
      status.textContent = isCopied ? 'Comando copiado' : 'Comando selecionado, copie pelo teclado';
      await pause(2000);
      button.textContent = 'Copiar';
      status.textContent = '';
    });
  }
}

enableCopy();
const session = await fetch('data/sessao.json').then((response) => response.json());
new Stage(document.querySelector('.scene'), session.calls).open();
