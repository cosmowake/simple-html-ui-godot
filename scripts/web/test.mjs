// Tests Simple HTML UI in a game that was exported for the web: node test.mjs <folder of the game>
// See scripts/web_test.sh.
import { open, serve, sleep } from './browser.mjs'

const WIDTH = 1100, HEIGHT = 750
// The game is 800x600 and keeps its shape; the panel is at (100, 50) in it, and 400x300.
const SCALE = HEIGHT / 600, LEFT = (WIDTH - 800 * SCALE) / 2
const at = (x, y) => [LEFT + (100 + x) * SCALE, (50 + y) * SCALE]

const server = await serve(process.argv[2])
const chrome = await open(server.url, { width: WIDTH, height: HEIGHT })
let passed = 0, failed = 0
function check(name, ok, info) {
  ok ? passed++ : failed++
  if (!ok) console.log('FAIL ', name, info === undefined ? '' : JSON.stringify(info))
}
function same(name, got, want) {
  check(name, JSON.stringify(got) === JSON.stringify(want), { got, want })
}
const near = (a, b) => a.every((n, i) => Math.abs(n - b[i]) < 0.6)
const close = (name, got, want) => check(name, got && near(got, want), { got, want })

// Runs GDScript in the game.
async function gd(code) {
  const { value, error } = JSON.parse(await chrome.evaluate(`(gd_call(${JSON.stringify(code)}), gd_answer)`))
  if (error) throw new Error(`${error}: ${code}`)
  return value
}
const frames = (n = 3) => chrome.evaluate(`new Promise(done => { let n = ${n}; const f = () => n-- ? requestAnimationFrame(f) : done(); f() })`)
const q = id => `panel.query("#${id}")`
const load = async html => { await gd(`panel.load_html(${JSON.stringify(html)})`); await frames(); await gd('forget()') }
const text = id => gd(q(id) + '.text')
const value = id => gd(q(id) + '.value')
const rect = id => gd(q(id) + '.get_rect()')
// What an element looks like to the browser.
const css = (id, property, pseudo) => chrome.evaluate(`getComputedStyle(simpleHtmlUi.find(${JSON.stringify('#' + id)}), ${JSON.stringify(pseudo ?? null)})[${JSON.stringify(property)}]`)
const middle = async id => { const [x, y, w, h] = await rect(id); return at(x + w / 2, y + h / 2) }
const hover = async id => { await chrome.move(...await middle(id)); await frames() }
const click = async (...p) => { await chrome.move(...p); await chrome.down(...p); await chrome.up(...p); await frames(4) }
const clickOn = async id => click(...await middle(id))
const press = async (key, modifiers) => { await chrome.key(key, modifiers); await frames(4) }
const focused = async () => await gd('is_null(panel.get_focused_element())') ? null : gd('panel.get_focused_element().id')
const logged = part => chrome.logs.some(l => l.includes(part))

for (let i = 0; ; i++) {
  await sleep(250)
  if (await chrome.evaluate('typeof gd_call === "function"')) break
  if (i > 240) { console.log(chrome.logs.join('\n')); throw new Error('the game does not start') }
}

const TESTS = {
  async files() {
    await gd('panel.load_file("res://ui/page.html")')
    await sleep(500)
    same('loaded', await gd('loads'), 1)
    check('a missing page', !await gd('panel.load_file("res://ui/no.html")') && logged('res://ui/no.html'))
    same('load_failed', await gd('failures.size()'), 1)
    same('the old page stays', await gd('is_null(panel.query("#root"))'), false)
    close('size of the whole page', (await rect('corner')), [390, 290, 10, 10])
    same(':root', (await rect('root'))[2], 30)
    close('vw and vh', (await rect('view')).slice(2), [200, 30])
    close('vh in an attribute', (await rect('tall')).slice(2), [10, 30])
    same('rem', (await rect('rem'))[2], 40)
    same('@media', (await rect('media'))[2], 77)
    same('stylesheet', (await rect('linked'))[2], 123)
    same('@import', (await rect('imported'))[2], 45)
    same('image', (await rect('img')).slice(2), [20, 10])
    check('font', (await rect('own'))[2] > (await rect('plain'))[2] + 2)
    check('background image', (await css('linked', 'backgroundImage')).includes('blob:'))
    same('src stays as it was', await gd(q('img') + '.get_attr("src")'), 'icon.png')
    await gd(q('img') + '.set_attr("src", "no.png")')
    check('a missing image', logged('cannot load res://ui/no.png'))
    await gd(q('img') + '.set_attr("src", "http://example.com/x.png")')
    check('nothing from the internet', logged('http://example.com/x.png') && !(await chrome.evaluate(`simpleHtmlUi.find('#img').src`)).includes('example'))
  },

  async fonts() {
    const fonts = ['16px "Noto Sans"', '16px sans-serif', '16px serif', '16px Nothing', 'normal 16px/20px Nothing, monospace']
    await load('<body style="font:16px Nothing">' + fonts.map((f, i) => `<span id="f${i}" style='position:absolute;font:${f}'>Some words will do</span>`).join('') + '<span id="none" style="position:absolute">Some words will do</span><b id="bold" style="position:absolute">Some words will do</b>')
    await sleep(200)
    const widths = []
    for (let i = 0; i < fonts.length; i++) widths.push((await rect('f' + i))[2])
    widths.push((await rect('none'))[2])
    check('always the same font', widths.every(w => w === widths[0]), widths)
    check('the one that comes with Simple HTML UI', await chrome.evaluate(`[...document.fonts].filter(f => /Noto Sans/.test(f.family) && f.status === 'loaded').length === 2`))
    check('bold', (await rect('bold'))[2] > widths[0] + 2)
  },

  async elements() {
    await load('<div id="hp" class="a">75</div><div id="card" class="card" style="position:absolute;left:50px;top:100px;width:80px;height:40px"><span id="inner">x</span></div><ul id="list"><li>one</li></ul>')
    check('the same element is the same object', await gd('same(panel.query("#hp"), panel.query("div"))'))
    same('nothing found', await gd('is_null(panel.query("#no"))'), true)
    same('bad selector', await gd('is_null(panel.query("]["))'), true)
    check('bad selector is reported', logged('bad selector: ]['))
    check('closest', await gd('same(panel.query("#inner").closest(".card"), panel.query("#card"))'))
    check('closest finds nothing', await gd('is_null(panel.query("#inner").closest("li"))'))
    same('tag', await gd(q('list') + '.tag'), 'ul')
    await gd(q('list') + '.append_html("<li>two</li>")')
    same('append_html', await gd('texts(panel.query("#list").query_all("li"))'), ['one', 'two'])
    await gd(q('list') + '.query("li").remove()')
    same('remove', await gd('texts(panel.query_all("li"))'), ['two'])
    await gd(q('list') + '.set_inner_html("<li data-bind=hp></li>")')
    await gd('panel.set_data({"hp": 5})')
    same('data', await gd('panel.query("li").text'), '5')
    await gd(q('hp') + '.set("text", "<b>9</b>")')
    same('text', [await text('hp'), await gd('panel.query_all("b").size()')], ['<b>9</b>', 0])
    await gd(q('hp') + '.toggle_class("b")')
    same('classes', [await gd(q('hp') + '.has_class("a")'), await gd(q('hp') + '.has_class("b")'), await gd(q('hp') + '.get_attr("class")')], [true, true, 'a b'])
    close('get_rect', await rect('card'), [50, 100, 80, 40])
    await gd(q('card') + '.set_style("width", "10vw")')
    close('set_style', await rect('card'), [50, 100, 40, 40])
    await gd(q('card') + '.remove_style("width")')
    check('remove_style', Math.abs((await rect('card'))[2] - 40) > 1)
    check('missing things are harmless', await gd(q('hp') + '.get_attr("no")') === '' && !await gd(q('hp') + '.has_attr("no")'))
  },

  async place() {
    await load('<body style="margin:0;background:#123"><div id="a" style="width:100px;height:50px"></div>')
    const box = () => chrome.evaluate(`(r => [r.x, r.y, r.width, r.height])(simpleHtmlUi.find('#a').getBoundingClientRect())`)
    const want = (x, y, w, h) => [...at(x, y), w * SCALE, h * SCALE]
    close('is where the panel is', await box(), want(0, 0, 100, 50))
    await gd('panel.set("position", Vector2(150, 50))')
    await frames()
    close('moves', await box(), want(50, 0, 100, 50))
    await gd('panel.set("scale", Vector2(2, 2))')
    await frames()
    close('grows', await box(), want(50, 0, 200, 100))
    close('but not on the inside', await rect('a'), [0, 0, 100, 50])
    await gd('panel.set("scale", Vector2(1, 1))')
    await gd('panel.set("position", Vector2(100, 50))')
    await gd('panel.set("modulate", Color(1, 1, 1, 0.5))')
    await frames()
    same('fades', await chrome.evaluate(`getComputedStyle(simpleHtmlUi.find('#a').getRootNode().host).opacity`), '0.5')
    await gd('panel.set("modulate", Color(1, 1, 1, 1))')
    await gd('set("visible", false)')
    await frames()
    check('hides', await chrome.evaluate(`!simpleHtmlUi.find('#a').checkVisibility({ visibilityProperty: true })`))
    await gd('set("visible", true)')
    await frames()
    check('shows', await chrome.evaluate(`simpleHtmlUi.find('#a').checkVisibility({ visibilityProperty: true })`))
    await gd('panel.set("size", Vector2(200, 300))')
    await gd(q('a') + '.set_style("width", "50vw")')
    close('the size of the panel', await rect('a'), [0, 0, 100, 50])
    await gd('panel.set("size", Vector2(400, 300))')
    await frames()
    // The background of the body covers the whole page, even if the body does not.
    const color = (x, y) => chrome.evaluate(`simpleHtmlUi.color_at(${at(x, y)})`)
    same('background', [await color(200, 20), await color(200, 250)], ['rgb(17, 34, 51)', 'rgb(17, 34, 51)'])
    await gd('panel.query("body").set_style("background", "#456")')
    same('another background', await color(200, 250), 'rgb(68, 85, 102)')
  },

  async mouse() {
    await load('<style>body{margin:0} button{position:absolute;left:10px;top:13px;width:100px;height:50px;background:#f00} button:hover{background:#0f0} button:active{background:#00f}</style><button id="b"><img id="i" style="width:30px;height:30px"></button>')
    await chrome.move(...at(300, 200)); await frames()
    same('before', await css('b', 'backgroundColor'), 'rgb(255, 0, 0)')
    await hover('b')
    same('hover', await css('b', 'backgroundColor'), 'rgb(0, 255, 0)')
    check('mouseenter', (await gd('events')).includes('mouseenter b'), await gd('events'))
    await chrome.down(...await middle('b'))
    same('active', await css('b', 'backgroundColor'), 'rgb(0, 0, 255)')
    await chrome.up(...await middle('b')); await frames()
    const events = await gd('events')
    same('click', events.filter(e => /^(pointer|click)/.test(e)).map(e => e.replace(/ i$/, ' b')), ['pointerdown b', 'pointerup b', 'click b'])
    check('position and button', (await gd('last_detail("click")')).replace(/\.0/g, '') === '{ "position": (60, 38), "button": 1 }', await gd('last_detail("click")'))
    same('nothing behind is clicked', await gd('presses'), 0)
    await gd('forget()')
    await click(...at(300, 200))
    same('empty space lets clicks through', [await gd('presses'), (await gd('events')).filter(e => /^(pointer|click)/.test(e))], [1, []])
    await gd('panel.set("mouse_passthrough", false)'); await frames()
    await click(...at(300, 200))
    same('or not', await gd('presses'), 1)
    await gd('panel.set("mouse_passthrough", true)'); await frames()
    await gd('forget()')
    await chrome.move(...await middle('b')); await chrome.down(...await middle('b'))
    await chrome.move(...at(300, 200), 1); await chrome.up(...at(300, 200)); await frames(4)
    const left = await gd('events')
    check('let go of outside', left.some(e => e.startsWith('pointerup')) && !left.some(e => e.startsWith('click')), left)
    same('nothing behind is clicked then', await gd('presses'), 0)
    await gd(q('b') + '.set_attr("disabled", "")')
    await gd('forget()')
    await clickOn('b')
    check('disabled', !(await gd('events')).some(e => e.startsWith('click')) && await gd('presses') === 0, await gd('events'))
  },

  async touch() {
    await load('<style>body{margin:0}</style><button id="b" style="position:absolute;left:10px;top:10px;width:100px;height:50px"></button>')
    await chrome.send('Emulation.setTouchEmulationEnabled', { enabled: true })
    await chrome.touch(...await middle('b')); await sleep(400)
    same('touch', (await gd('events')).filter(e => /^(pointer|click)/.test(e)), ['pointerdown b', 'pointerup b', 'click b'])
    same('nothing behind is touched', await gd('presses'), 0)
    await chrome.touch(...at(300, 200)); await sleep(400)
    same('empty space lets touches through', await gd('presses'), 1)
    await chrome.send('Emulation.setTouchEmulationEnabled', { enabled: false })
  },

  async fields() {
    await load('<style>body{margin:0} body>*{position:absolute}</style><input id="name" maxlength="5" placeholder="Name" style="top:10px"><input id="on" type="checkbox" style="top:60px"><textarea id="note" style="top:100px"></textarea><form style="top:200px"><input id="inform"></form>')
    await clickOn('name')
    same('click focuses', await focused(), 'name')
    await gd('forget()')
    await chrome.type('abc'); await frames(4)
    same('typing', await value('name'), 'abc')
    same('letters stay here', (await gd('keys')).filter(k => k[0] !== '-'), []) // only that they are let go of
    const events = await gd('events')
    check('events', events[0] === 'keydown name' && events.includes('input name') && events.includes('keyup name'), events)
    check('input has a value', (await gd('last_detail("input")')).includes('"value": "abc"'), await gd('last_detail("input")'))
    check('keydown has details', /"key": "c", "keycode": 67, "echo": false/.test(await gd('last_detail("keydown")')), await gd('last_detail("keydown")'))
    await chrome.type('defg'); await frames()
    same('maxlength', await value('name'), 'abcde')
    await gd(q('name') + '.set("value", "x")')
    same('value', await value('name'), 'x')
    await press('Escape')
    same('Escape leaves', await focused(), null)
    await gd('forget()')
    await press('a')
    check('then keys are for the game', (await gd('keys')).includes('A'), await gd('keys'))
    await clickOn('name')
    await click(...at(390, 290))
    same('a click somewhere else leaves', await focused(), null)
    await clickOn('on')
    same('checkbox', [await gd(q('on') + '.checked'), (await gd('last_detail("input")')).includes('"true"')], [true, true])
    await gd(q('on') + '.set("checked", false)')
    same('checked', await gd(q('on') + '.checked'), false)
    await clickOn('inform')
    await press('Enter'); await sleep(200)
    same('a form stays', await focused(), 'inform')
    await press('Escape')
  },

  async keyboard() {
    await load('<style>body{margin:0} body>*{position:absolute;width:80px;height:30px} :focus-visible{outline:3px solid #f0f}</style><button id="a">A</button><button id="b" style="left:100px">B</button><button id="c" style="top:100px" disabled>C</button><button id="d" style="top:150px">D</button><input id="f" style="top:200px">')
    await gd('panel.release_focus()')
    await gd('panel.grab_focus()'); await frames(4)
    same('the first', await focused(), 'a')
    same(':focus-visible', await css('a', 'outlineWidth'), '3px')
    await press('ArrowRight')
    same('arrow', await focused(), 'b')
    await press('ArrowDown')
    same('skips what is disabled', await focused(), 'd')
    await gd('forget()')
    await press('Enter')
    check('Enter', (await gd('events')).filter(e => e === 'click d').length === 1, await gd('events'))
    check('keydown', (await gd('events')).includes('keydown d'))
    await press('ArrowDown')
    same('into a field', await focused(), 'f')
    await press('a')
    await press('ArrowUp')
    same('and out again', [await focused(), await value('f')], ['d', 'a'])
    await gd('forget()')
    await press('x')
    check('other keys are for the game', (await gd('keys')).includes('X'), await gd('keys'))
    await press('Tab')
    same('Tab', await focused(), 'f')
    await press('Tab', 8)
    same('Shift+Tab', await focused(), 'd')
    await gd('pad(11)'); await frames(4) // up
    same('gamepad', await focused(), 'a')
    await gd('forget()')
    await gd('pad(0)'); await frames(4)
    check('gamepad A', (await gd('events')).filter(e => e === 'click a').length === 1, await gd('events'))
    await gd(q('d') + '.focus()'); await frames()
    check('focus()', await gd(q('d') + '.has_focus()'))
    await gd(q('d') + '.blur()'); await frames()
    same('blur()', await focused(), null)
    await gd('panel.release_focus()')
    await gd('panel.set("focusable", false)'); await frames()
    await clickOn('a')
    await gd('forget()')
    await press('y')
    same('a HUD leaves the keyboard alone', [await focused(), (await gd('keys')).includes('Y')], [null, true])
    await clickOn('f')
    await press('z')
    same('also its fields', [await value('f'), (await gd('keys')).includes('Z')], ['a', true])
    await gd('panel.set("focusable", true)'); await frames()
  },

  async focusAndGame() {
    // Godot must not think that the player has gone to another window.
    await load('<button id="a">A</button>')
    await chrome.evaluate(`window.blurs = 0; document.querySelector('canvas').addEventListener('blur', () => blurs++)`)
    await press('q')
    await clickOn('a')
    same('the game does not lose the focus', await chrome.evaluate('blurs'), 0)
    await chrome.evaluate(`window.dispatchEvent(new FocusEvent('blur'))`)
    same('unless the player does', await chrome.evaluate('blurs'), 1)
    await gd('panel.release_focus()'); await frames(4)
    same('and has the keyboard again', await chrome.evaluate(`document.activeElement.tagName`), 'CANVAS')
  },

  async slider() {
    await load('<style>body{margin:0} body>*{position:absolute}</style><input id="r" type="range" style="width:116px;left:10px;top:10px"><input id="s" type="range" min="-10" max="10" step="5" value="0" style="left:10px;top:50px"><input id="off" type="range" disabled style="left:10px;top:90px">')
    same('slider', [await value('r'), await gd(q('r') + '.tag'), await gd('panel.query_all("input[type=range]").size()')], ['50', 'input', 3])
    const [, y] = await middle('r')
    const x = n => at(n, 0)[0]
    await click(x(43), y)
    same('click', await value('r'), '25')
    same('knob', await css('r', 'left', '::after'), '25px')
    check('input', (await gd('events')).includes('input r') && (await gd('last_detail("input")')).includes('"25"'))
    await chrome.down(x(43), y); await chrome.move(x(93), y + 100, 1); await chrome.up(x(93), y + 100); await frames()
    same('drag', await value('r'), '75')
    await gd(q('r') + '.set("value", "0")'); await frames()
    same('set', [await value('r'), await css('r', 'left', '::after')], ['0', '0px'])
    await gd(q('s') + '.focus()'); await frames()
    await press('ArrowRight')
    same('keys', await value('s'), '5')
    await clickOn('off')
    same('disabled', await value('off'), '50')
  },

  async list() {
    await load('<style>body{margin:0} select{position:absolute;box-sizing:border-box;left:10px;width:100px;height:30px} select-list{background:#00f} option{height:20px;padding:0}</style><select id="l" style="top:10px"><option value="low">Low</option><option value="mid" selected>Middle</option><option disabled>Never</option><option>High</option></select><select id="b" style="top:265px"><option>A</option><option>B</option><option>C</option></select>')
    const open = id => gd(`panel.query("#${id} select-list").get_rect().size.y > 0.0`)
    const option = async (id, i) => { const [x, y, w, h] = await gd(`panel.query_all("#${id} option")[${i}].get_rect()`); return at(x + w / 2, y + h / 2) }
    same('list', [await value('l'), await gd('panel.query("#l select-value").text'), await gd(q('l') + '.tag'), await open('l')], ['mid', 'Middle', 'select', false])
    await clickOn('l')
    same('opens', await open('l'), true)
    close('below', (await gd('panel.query("#l select-list").get_rect()')).slice(0, 2), [10, 40])
    await click(...await option('l', 2))
    same('disabled', await open('l'), true)
    await gd('forget()')
    await click(...await option('l', 3))
    same('choose', [await value('l'), await gd('panel.query("#l select-value").text'), await open('l')], ['High', 'High', false])
    check('input', (await gd('events')).includes('input l') && (await gd('last_detail("input")')).includes('"High"'))
    await clickOn('l')
    await click(...at(390, 200))
    same('a click somewhere else closes', await open('l'), false)
    await clickOn('b')
    const [, top, , height] = await gd('panel.query("#b select-list").get_rect()')
    check('above', Math.abs(top + height - 265) < 0.6, [top, height])
    await press('Escape')
    same('Escape', [await open('b'), await focused()], [false, 'b'])
    await press('Enter')
    await gd('pad(12)'); await frames(4)
    await press('Enter')
    same('keys', [await value('b'), await open('b'), await focused()], ['B', false, 'b'])
    await gd(q('l') + '.set("value", "low")')
    same('set', await value('l'), 'low')
    await gd(q('b') + '.set_inner_html("<option>X</option><option selected>Y</option>")'); await frames()
    same('other options', await value('b'), 'Y')
    await gd(q('b') + '.append_html("<option>Z</option>")'); await frames()
    same('more options', await gd('panel.query_all("#b select-list option").size()'), 3)
    await clickOn('b')
    await gd(q('b') + '.remove()')
    await press('ArrowDown'); await press('Escape'); await click(...at(390, 200))
    check('remove an open list', !chrome.logs.some(l => l.startsWith('EXCEPTION')), chrome.logs.filter(l => l.startsWith('EXCEPTION')))
  },

  async safety() {
    await load('<a id="link" href="https://example.com">link</a><div id="box"></div>')
    await clickOn('link'); await sleep(200)
    check('links do not leave the game', !(await chrome.evaluate('location.href')).includes('example'))
    for (const type of ['auxclick', 'click']) {
      const prevented = await chrome.evaluate(`!simpleHtmlUi.find('#link').dispatchEvent(new MouseEvent('${type}', { button: 1, bubbles: true, composed: true, cancelable: true }))`)
      check(type + ' on a link', prevented)
    }
    await gd(q('box') + `.set_attr("srcset", "http://example.com/x.png 1x")`)
    check('no srcset', !await gd(q('box') + '.has_attr("srcset")'))
    await gd(q('box') + `.set_inner_html("<img src=x onerror='window.evil=1'><script>window.evil=2</script><iframe srcdoc='<script>parent.evil=3</script>'></iframe><svg><script>window.evil=4</script></svg><button id=e onclick='window.evil=5'>x</button>")`)
    await gd(q('box') + `.set_attr("onclick", "window.evil=6")`)
    await clickOn('e'); await sleep(300)
    check('pages cannot run scripts', await chrome.evaluate('window.evil === undefined'), await chrome.evaluate('window.evil'))
  },

  async fullscreen() {
    await load('<button id="b" style="position:absolute;left:10px;top:10px;width:100px;height:50px">B</button>')
    await gd('get_window().set("mode", 3)')
    await sleep(700)
    same('it is fullscreen', [await chrome.evaluate('!!document.fullscreenElement'), await gd('get_window().mode')], [true, 3])
    await clickOn('b')
    check('pages are over a fullscreen game', (await gd('events')).includes('click b') && await gd('presses') === 0, await gd('events'))
    await gd('get_window().set("mode", 0)')
    await sleep(500)
    same('and back', [await chrome.evaluate('!!document.fullscreenElement'), await gd('get_window().mode')], [false, 0])
  },

  async viewports() {
    const box = () => chrome.evaluate(`(r => r && [r.x, r.y, r.width, r.height])(simpleHtmlUi.find('#in')?.getBoundingClientRect())`)
    await gd('add_viewport(true)'); await frames(5)
    close('in a container', await box(), [...at(30, 40), 100 * SCALE, 50 * SCALE])
    await gd('remove_viewport()'); await frames(5)
    await gd('add_viewport(false)'); await frames(5)
    check('in none', await chrome.evaluate(`!simpleHtmlUi.find('#in').checkVisibility({ visibilityProperty: true })`) && logged('in a viewport of its own'))
    await gd('remove_viewport()'); await frames(5)
  },

  async cursor() {
    await load('<button id="b" style="position:absolute;left:10px;top:10px;width:100px;height:50px">B</button>')
    await chrome.evaluate(`document.querySelector('canvas').style.cursor = 'none'`); await frames()
    same('a hidden cursor is hidden here too', await css('b', 'cursor'), 'none')
    await chrome.evaluate(`document.querySelector('canvas').style.cursor = 'auto'`); await frames()
    await gd(q('b') + '.set_style("cursor", "pointer")')
    same('pages can have their own', await css('b', 'cursor'), 'pointer')
  },

  async paused() {
    await load('<button id="b" style="position:absolute;left:10px;top:10px;width:100px;height:50px">B</button>')
    const left = () => chrome.evaluate(`simpleHtmlUi.find('#b').getBoundingClientRect().x`)
    const before = await left()
    await gd('get_tree().set("paused", true)')
    await gd('panel.set("position", Vector2(140, 50))'); await frames()
    check('a page still moves', Math.abs(await left() - before - 40 * SCALE) < 0.6, [before, await left()])
    await gd('panel.set("position", Vector2(100, 50))'); await frames()
    await clickOn('b')
    check('but is asleep', !(await gd('events')).some(e => /^(pointer|click)/.test(e)), await gd('events'))
    await gd('panel.set("process_mode", 3)'); await frames()
    await clickOn('b')
    check('unless it is a menu', (await gd('events')).includes('click b'), await gd('events'))
    await gd('panel.set("process_mode", 0)')
    await gd('get_tree().set("paused", false)'); await frames()
  },

  async sharp() {
    await load('<button id="b" style="position:absolute;left:10px;top:10px;width:100px;height:50px">B</button>')
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: WIDTH, height: HEIGHT, deviceScaleFactor: 2, mobile: false })
    await sleep(700)
    same('the canvas is sharp', await chrome.evaluate(`document.querySelector('canvas').width`), WIDTH * 2)
    const box = await chrome.evaluate(`(r => [r.x, r.y, r.width, r.height])(simpleHtmlUi.find('#b').getBoundingClientRect())`)
    close('pages are as big as before', box, [...at(10, 10), 100 * SCALE, 50 * SCALE])
    await gd('forget()')
    await clickOn('b')
    check('and work', (await gd('events')).includes('click b') && /\(60/.test(await gd('last_detail("click")')), await gd('last_detail("click")'))
    await chrome.send('Emulation.setDeviceMetricsOverride', { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false })
    await sleep(700)
  },

  async scrolling() {
    await load('<style>body{margin:0} #s{position:absolute;width:200px;height:100px;overflow:scroll} #s p{height:50px;margin:0}</style><div id="s">' + [...Array(10).keys()].map(i => `<p id="p${i}">${i}</p>`).join('') + '</div>')
    const [x, y] = await middle('s')
    await chrome.mouse('mouseWheel', x, y, { deltaX: 0, deltaY: 100 }); await sleep(400)
    check('wheel', (await rect('p0'))[1] < -10, await rect('p0'))
    await gd(q('p9') + '.scroll_into_view()'); await sleep(200)
    const r = await rect('p9')
    check('scroll_into_view', Math.abs(r[1] - 50) < 1, r)
  },

  async several() {
    await load('<body style="margin:0"><div id="one" style="height:50px;background:#f00"></div>')
    await gd('add_second()'); await frames()
    const top = () => chrome.evaluate(`simpleHtmlUi.color_at(${at(100, 20)})`)
    same('a later panel is on top', await top(), 'rgb(0, 0, 255)')
    await gd('move_child(panel, -1)'); await frames()
    same('in the order of the tree', await top(), 'rgb(255, 0, 0)')
    await gd('remove_second()'); await frames(5)
    same('gone', await chrome.evaluate('simpleHtmlUi.panels.size'), 1)
  },
}

const only = process.argv[3]
for (const [name, test] of Object.entries(TESTS)) {
  if (only && name !== only) continue
  try {
    await test()
  } catch (error) {
    check(name, false, error.message.split('\n')[0])
  }
}
for (const bad of chrome.logs.filter(l => /EXCEPTION|SCRIPT ERROR/.test(l))) check('no errors', false, bad)
if (process.env.LOGS) console.log(chrome.logs.join('\n'))
await chrome.close()
server.close()
console.log(`${passed} passed, ${failed} failed`)
process.exit(failed ? 1 : 0)
