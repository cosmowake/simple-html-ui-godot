// Shows Simple HTML UI pages on the web. Here the browser itself does it, in a layer over the game: every panel
// is an element with a shadow tree, so that the styles of pages do not get mixed up. web_panel.gd is the
// other half of this.
(() => {
'use strict'
if (window.simpleHtmlUi) return

const canvas = document.getElementById('canvas') ?? document.querySelector('canvas')

// The layer. Being a popover keeps it above the game when that is fullscreen.

const overlay = document.createElement('div')
const stage = document.createElement('div') // what is in it is measured in the pixels of the canvas
overlay.id = 'simple-html-ui'
overlay.style.cssText = 'all: initial; position: fixed; inset: auto; margin: 0; padding: 0; border: 0; background: none; overflow: hidden; pointer-events: none; z-index: 2147483647'
stage.style.cssText = 'all: initial; position: absolute; left: 0; top: 0; pointer-events: none; transform-origin: 0 0'
overlay.append(stage)
document.body.append(overlay)

let toCanvas = 1 // how big a pixel of the canvas is

function fit() {
  const rect = canvas.getBoundingClientRect()
  toCanvas = rect.width / canvas.width || 1
  Object.assign(overlay.style, { left: rect.left + 'px', top: rect.top + 'px', width: rect.width + 'px', height: rect.height + 'px' })
  stage.style.transform = `scale(${toCanvas})`
  stage.style.cursor = canvas.style.cursor
}

function raise() {
  if (!overlay.showPopover) return
  overlay.popover = 'manual'
  const focused = panelWithFocus()?.active()
  if (overlay.matches(':popover-open')) overlay.hidePopover()
  overlay.showPopover()
  focused?.focus({ preventScroll: true })
}

new ResizeObserver(fit).observe(canvas)
new MutationObserver(fit).observe(canvas, { attributes: true, attributeFilter: ['width', 'height', 'style'] })
window.addEventListener('resize', fit)
window.addEventListener('scroll', fit)
for (const type of ['fullscreenchange', 'webkitfullscreenchange']) document.addEventListener(type, () => { fit(); raise() })

// In a fullscreen element nothing but what is inside it can be clicked, so it must not be the canvas.
const root = document.documentElement
for (const name of ['requestFullscreen', 'webkitRequestFullscreen']) {
  if (canvas[name]) canvas[name] = (...args) => root[name](...args)
}
for (const name of ['fullscreenElement', 'webkitFullscreenElement']) {
  const real = Object.getOwnPropertyDescriptor(Document.prototype, name)?.get
  const get = () => { const element = real.call(document); return element === root ? canvas : element } // for Godot
  if (real) Object.defineProperty(document, name, { get, configurable: true })
}
for (const type of ['fullscreenchange', 'webkitfullscreenchange']) {
  window.addEventListener(type, event => {
    if (event.target !== root) return
    event.stopImmediatePropagation()
    canvas.dispatchEvent(new Event(type, { bubbles: true }))
  }, true)
}

// Godot takes it for leaving the game when the canvas loses the focus.
for (const type of ['blur', 'focus']) {
  window.addEventListener(type, event => {
    if (event.target === canvas && event.relatedTarget && overlay.contains(event.relatedTarget)) event.stopImmediatePropagation()
    // And it does not hear of really leaving the game if the page has the focus.
    if (event.target === window && overlay.contains(document.activeElement)) canvas.dispatchEvent(new FocusEvent(type))
  }, true)
}

// Files of the game

const urls = new Map() // path -> blob URL
let reader, baseCss = ''

/** As base64, or an empty string. */
function readFile(path, user) {
  api.answer = ''
  reader(path, user)
  return api.answer
}

function bytes(base64) {
  return Uint8Array.from(atob(base64), c => c.charCodeAt(0))
}

/** The path that a link leads to, or null if it is not a file of the game. */
function resolve(link, base) {
  const full = link.match(/^(res|user):\/\/\/?(.*)$/)
  const [, scheme, folder] = full ? [null, full[1], ''] : base.match(/^(res|user):\/\/\/?(.*)$/) ?? [null, 'res', '']
  let url
  try {
    url = new URL(full ? full[2] : link, 'http://shui/' + folder)
  } catch {
    return null
  }
  return url.origin === 'http://shui' ? `${scheme}://${decodeURIComponent(url.pathname.slice(1))}` : null
}

const TYPES = { svg: 'image/svg+xml', png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif' }

/** A URL that the browser can load. */
function urlOf(link, base) {
  link = link.trim()
  if (link === '' || /^(data:|blob:|#)/i.test(link)) return link
  const path = resolve(link, base)
  if (!path) {
    readFile(link, base) // which reports it
    return 'data:,'
  }
  if (!urls.has(path)) {
    const data = readFile(path, base)
    if (!data) return 'data:,'
    const isPng = data.startsWith('iVBORw0KGgo') // Godot keeps imported images in another form
    const type = isPng ? TYPES.png : TYPES[path.split('.').pop().toLowerCase()] ?? ''
    urls.set(path, URL.createObjectURL(new Blob([bytes(data)], { type })))
  }
  return urls.get(path)
}

// CSS. A panel is not a document of its own, so whatever refers to that is replaced.

const STRING = /"(?:\\[\s\S]|[^"\\])*"|'(?:\\[\s\S]|[^'\\])*'/

/** Replaces outside of strings and url(). */
function outside(text, replace) {
  const parts = text.split(new RegExp(`(url\\([^)"']*\\)|${STRING.source})`, 'i'))
  return parts.map((part, i) => i % 2 ? part : replace(part)).join('')
}

const unquote = text => text.trim().replace(/^(['"])([\s\S]*)\1$/, '$2')

function cssValue(name, value, base) {
  value = value.replace(new RegExp(`url\\(\\s*(${STRING.source}|[^)"']*)\\s*\\)`, 'gi'), (_, link) => `url("${urlOf(unquote(link), base)}")`)
  if (/^font(-family)?$/i.test(name.trim())) {
    // Games look the same everywhere, so there are no other fonts than the one that comes with Simple HTML UI.
    value = outside(value, v => v.replace(/(^|[\s,])(sans-serif|serif|monospace|system-ui)(?=\s*(,|!|$))/gi, '$1"Noto Sans"'))
    if (!/^\s*(inherit|initial|unset|revert|revert-layer)\s*(!|$)/i.test(value)) value = value.replace(/\s*(!\s*important\s*)?$/i, ', "Noto Sans" $1')
  }
  return outside(value, v => v
    .replace(/(^|[^\w.#-])([+-]?(?:\d+\.?\d*|\.\d+))(?:[sld]?)(vw|vh|vmin|vmax)\b/gi, (_, before, n, unit) => `${before}${n}cq${unit.slice(1)}`)
    .replace(/(^|[^\w.#-])([+-]?(?:\d+\.?\d*|\.\d+))rem\b/gi, '$1calc($2 * var(--shui-rem))'))
}

function declaration(text, base, inFontFace) {
  const colon = text.indexOf(':')
  return colon < 0 ? text : text.slice(0, colon + 1) + cssValue(inFontFace ? '' : text.slice(0, colon), text.slice(colon + 1), base)
}

/** What is at the top level, between commas. */
function split(text) {
  const out = ['']
  let depth = 0
  for (const part of text.split(new RegExp(`(${STRING.source}|[(),[\\]])`))) {
    if (part === '(' || part === '[') depth++
    if (part === ')' || part === ']') depth--
    if (part === ',' && depth === 0) out.push('')
    else out[out.length - 1] += part ?? ''
  }
  return out
}

/** Browsers do not let pages style these, so others stand in for them. */
function selector(text) {
  text = text.split(/(\[[^\]]*\])/).map((part, i) => i % 2 ? part : part
    .replace(/:root\b/g, 'html:not(.shui-none)')
    .replace(/:disabled\b/g, ':is(:disabled, [disabled])')
    .replace(/:focus-visible\b/g, ':focus') // browsers do not show it after a click
    .replace(/(^|[\s>+~,(])select(?![\w-])/g, '$1shui-select')
    .replace(/(^|[\s>+~,(])input(?![\w-])/g, '$1:is(input, shui-range)')).join('')
  return split(text).flatMap(s => /::?before\s*$/.test(s) ? [s, s.replace(/::?before\s*$/, '::placeholder')] : [s]).join(',')
}

const PANEL_FEATURES = /^\s*\(\s*(min-|max-)?(width|height|aspect-ratio|orientation)\b[^()]*\)\s*$/i

/** Questions about the size are about the panel, not the window. */
function media(text) {
  text = text.replace(/\(\s*prefers-color-scheme\s*:\s*dark\s*\)/gi, '(min-width: 0px)').replace(/\(\s*prefers-color-scheme\s*:\s*light\s*\)/gi, '(max-width: 0px)')
  const queries = split(text).map(q => q.replace(/^\s*(only\s+)?(screen|all)\s+and\s+/i, '').split(/\s+and\s+/i))
  if (!queries.every(q => q.every(f => PANEL_FEATURES.test(f)))) return '@media ' + text
  return '@container shui ' + queries.map(q => q.length > 1 ? `(${q.join(' and ')})` : q[0]).join(' or ')
}

const fontFaces = new Set()

function addFont(css) {
  if (fontFaces.has(css)) return
  fontFaces.add(css)
  const style = document.createElement('style') // in a shadow tree they have no effect
  style.textContent = `@font-face {${css}}`
  document.head.append(style)
}

function stylesheet(text, base, depth = 0) {
  text = text.replace(new RegExp(`(${STRING.source})|/\\*[\\s\\S]*?(?:\\*/|$)`, 'g'), '$1')
  let at = 0
  // Up to one of { } ; that is not in a string or in parentheses.
  function chunk() {
    const start = at
    let parens = 0
    for (; at < text.length; at++) {
      const c = text[at]
      if (c === '"' || c === "'") {
        const string = text.slice(at).match(new RegExp('^' + `(?:${STRING.source})`))
        at += string ? string[0].length - 1 : 0
      } else if (c === '\\') at++
      else if (c === '(' || c === '[') parens++
      else if (c === ')' || c === ']') parens = Math.max(0, parens - 1)
      else if (c === '}' || (!parens && (c === '{' || c === ';'))) break
    }
    return text.slice(start, at).trim()
  }
  function imported(rule) {
    const found = rule.match(new RegExp(`^@import\\s+(?:url\\(\\s*)?(${STRING.source}|[^\\s)"']+)\\s*\\)?\\s*([\\s\\S]*)$`, 'i'))
    const path = found && resolve(unquote(found[1]), base)
    if (!path || depth > 10) return ''
    const css = stylesheet(new TextDecoder().decode(bytes(readFile(path, base))), path, depth + 1)
    return found[2] ? `${media(found[2])} {${css}}` : css
  }
  function block(inKeyframes, inFontFace) {
    let out = ''
    for (;;) {
      const head = chunk()
      const end = text[at++]
      if (end !== '{') {
        if (/^@import\b/i.test(head)) out += imported(head)
        else if (/^@(charset|namespace)\b/i.test(head)) out += ''
        else if (head) out += (head[0] === '@' ? head : declaration(head, base, inFontFace)) + ';'
        if (end !== ';') return out
        continue
      }
      const inside = block(inKeyframes || /^@(-webkit-)?keyframes\b/i.test(head), /^@font-face\b/i.test(head))
      if (/^@font-face\b/i.test(head)) addFont(inside)
      else if (/^@media\b/i.test(head)) out += `${media(head.slice(6))} {${inside}}`
      else out += `${head[0] === '@' || inKeyframes ? head : selector(head)} {${inside}}`
    }
  }
  let out = ''
  while (at < text.length) out += block(false)
  return out
}

const inlineStyle = (text, base) => stylesheet(text, base)

// What every page starts with. forms.css comes after it.
const BASE_CSS = `
html, body { display: block; pointer-events: none; }
body > * { pointer-events: auto; }
head { display: none; }
* { user-select: none; -webkit-user-select: none; }
input, textarea { user-select: text; -webkit-user-select: text; font-family: sans-serif; font-size: 13.3333px; }
button, select { font-family: sans-serif; }
button, input, textarea { appearance: none; -webkit-appearance: none; box-sizing: border-box; margin: 0; border-radius: 0; line-height: normal; }
button { border: 1px solid #999; border-radius: 1px; padding: 1px 6px; color: #000; background: #efefef; font-size: inherit; text-align: center; }
input, textarea { border: 1px solid #999; padding: 2px; color: #000; background: #fff; }
input[type=checkbox], input[type=radio] { appearance: auto; -webkit-appearance: auto; width: 13px; height: 13px; accent-color: currentcolor; }
button, label { cursor: inherit; }
textarea { resize: none; }
img { -webkit-user-drag: none; }
[inert] { pointer-events: none; }
:focus-visible { outline: 2px solid #4d90fe; }
option { min-height: 0; }
`
const HOST_CSS = `
:host { all: initial; position: absolute; left: 0; top: 0; display: block; transform-origin: 0 0; overflow: hidden; contain: layout paint; container: shui / size;
  pointer-events: none; touch-action: manipulation; -webkit-tap-highlight-color: transparent; cursor: inherit; color: #000; font: 16px "Noto Sans";
  -webkit-font-smoothing: antialiased; -moz-osx-font-smoothing: grayscale; }
:host > * { pointer-events: none; }
shui-back, shui-view { display: block; position: absolute; inset: 0; pointer-events: none; }
shui-view { overflow: auto; overscroll-behavior: none; scrollbar-width: none; }
shui-view[shui-all], shui-view[shui-all] > html, shui-view[shui-all] > html > body { pointer-events: auto; }
[shui-bare] { background: none !important; }
`

// HTML

const originals = new WeakMap() // element -> attributes as the page has them

function setLink(element, name, link, base) {
  if (!originals.has(element)) originals.set(element, {})
  originals.get(element)[name] = link
  element.setAttribute(name, urlOf(link, base))
}

const isLink = (element, name) => name === 'poster' || (name === 'src') ||
  ((name === 'href' || name === 'xlink:href') && /^(image|use|feImage)$/i.test(element.localName))

function replaceWith(element, name) {
  const other = document.createElement(name)
  for (const { name, value } of element.attributes) other.setAttribute(name, value)
  other.append(...element.childNodes)
  element.replaceWith(other)
  return other
}

/** Makes HTML fit to be shown here, before it is. */
function prepare(root, base) {
  for (const element of root.querySelectorAll('script, iframe, frame, object, embed, meta, base, noscript')) element.remove()
  for (const element of root.querySelectorAll('template')) prepare(element.content, base)
  for (let element of [...root.querySelectorAll('*')]) {
    for (const { name, value } of [...element.attributes]) {
      if (/^on/i.test(name) || name === 'srcset') element.removeAttribute(name)
      else if (name === 'style') element.setAttribute('style', inlineStyle(value, base))
      else if (name === 'autofocus') { element.removeAttribute(name); element.setAttribute('shui-autofocus', '') }
      else if (isLink(element, name)) setLink(element, name, value, base)
    }
    if (element.localName === 'link') {
      const path = /\bstylesheet\b/i.test(element.rel) && resolve(element.getAttribute('href') ?? '', base)
      const css = path && new TextDecoder().decode(bytes(readFile(path, base)))
      if (css) {
        const style = document.createElement('style')
        style.textContent = element.media ? `${media(element.media)} {${stylesheet(css, path)}}` : stylesheet(css, path)
        element.replaceWith(style)
      } else {
        element.remove()
      }
    } else if (element.localName === 'style') {
      element.textContent = stylesheet(element.textContent, base)
    } else if (element.localName === 'select') {
      replaceWith(element, 'shui-select')
    } else if (element.localName === 'input' && element.getAttribute('type')?.toLowerCase() === 'range') {
      replaceWith(element, 'shui-range')
    }
  }
}

// Elements, as Godot knows them: by number

const keys = new WeakMap(), elements = new Map()
let count = 0
const gone = new FinalizationRegistry(key => elements.delete(key))

function keyOf(element) {
  if (!element) return 0
  if (!keys.has(element)) {
    keys.set(element, ++count)
    elements.set(count, new WeakRef(element))
    gone.register(element, count)
  }
  return keys.get(element)
}

const isField = element => !!element?.matches('textarea, input:not([type=checkbox], [type=radio], [type=button], [type=submit], [type=reset], [type=color], [type=file])')
const isDisabled = element => element.hasAttribute('disabled')
const number = (element, name, otherwise) => { const n = parseFloat(element.getAttribute(name)); return Number.isFinite(n) ? n : otherwise }

// Sliders. This and the lists do the same as forms.rs.

function range(element) {
  const min = number(element, 'min', 0), max = Math.max(min, number(element, 'max', 100))
  let step = number(element, 'step', 1)
  if (element.getAttribute('step') === 'any') step = 0
  else if (step <= 0) step = 1
  const nearest = value => {
    value = Math.min(Math.max(value, min), max)
    if (!step) return value
    const last = Math.floor((max - min) / step + 1e-9)
    return Math.round((min + Math.min(Math.round((value - min) / step), last) * step) * 1e9) / 1e9
  }
  return { min, max, step, nearest, value: nearest(number(element, 'value', (min + max) / 2)) }
}

function showRange(element) {
  const { min, max, value } = range(element)
  element.style.setProperty('--value', max > min ? (value - min) / (max - min) : 0)
}

// Lists

const part = (select, name) => [...select.children].find(e => e.localName === name)
const optionsOf = select => [...select.querySelectorAll('option')]
const chosen = select => optionsOf(select).findLast(o => o.hasAttribute('selected')) ?? optionsOf(select).find(o => !isDisabled(o))
const optionValue = option => option.getAttribute('value') ?? option.textContent.trim()

function showChosen(select) {
  part(select, 'select-value').textContent = chosen(select)?.textContent.trim() ?? ''
}

function choose(select, option) {
  for (const other of optionsOf(select)) other.removeAttribute('selected')
  option.setAttribute('selected', '')
  showChosen(select)
}

function setUpSelect(select) {
  const loose = [...select.children].filter(e => e.localName === 'option' || e.localName === 'optgroup')
  if (!part(select, 'select-list')) select.append(document.createElement('select-value'), document.createElement('select-list'))
  part(select, 'select-list').append(...loose)
  for (const option of optionsOf(select)) option.tabIndex = -1
  showChosen(select)
}

class Panel {
  constructor(emit) {
    this.emit = emit
    this.base = 'res://'
    this.focusable = true
    this.matrix = new DOMMatrix()
    this.last = null // what had the focus
    this.list = null // the one that is open
    this.slider = null // the one that is being dragged
    this.pressed = false
    this.host = document.createElement('div')
    const shadow = this.host.attachShadow({ mode: 'open' })
    const style = document.createElement('style')
    style.textContent = `@layer shui { ${stylesheet(BASE_CSS + baseCss, 'res://')} } ${HOST_CSS}`
    this.back = document.createElement('shui-back')
    this.view = document.createElement('shui-view')
    shadow.append(style, this.back, this.view)
    stage.append(this.host)
    this.listen()
  }

  destroy() {
    if (panelWithFocus() === this) canvas.focus({ preventScroll: true })
    this.host.remove()
    api.panels.delete(this)
  }

  // Called by Godot

  load(html, base) {
    if (panelWithFocus() === this) canvas.focus({ preventScroll: true })
    this.base = base
    this.last = this.list = this.slider = null
    this.pressed = false
    const page = new DOMParser().parseFromString(html, 'text/html')
    prepare(page, base)
    this.view.replaceChildren(document.adoptNode(page.documentElement))
    this.changed()
  }

  clear() {
    this.view.replaceChildren()
  }

  place(a, b, c, d, e, f, width, height, opacity, shown, awake, all, focusable) {
    fit()
    this.matrix = new DOMMatrix([a, b, c, d, e, f])
    Object.assign(this.host.style, { transform: this.matrix.toString(), width: width + 'px', height: height + 'px',
      opacity, visibility: shown ? '' : 'hidden' })
    this.view.toggleAttribute('shui-all', all)
    this.view.inert = !awake
    this.focusable = focusable
    if (!shown || !focusable) this.lose()
    if (this.list) this.placeList()
  }

  order(index) {
    this.host.style.zIndex = index
  }

  hit(x, y) {
    const p = this.matrix.transformPoint(new DOMPoint(x, y))
    const origin = overlay.getBoundingClientRect()
    const found = this.host.shadowRoot.elementFromPoint(origin.x + p.x * toCanvas, origin.y + p.y * toCanvas)
    return !!found && this.view.contains(found) && found !== this.view
  }

  /** -1 if the selector makes no sense. */
  find_one(key, text) {
    try {
      const root = key ? this.at(key) : this.view
      return keyOf(root?.querySelector(selector(text)))
    } catch {
      return -1
    }
  }

  find_all(key, text) {
    try {
      const root = key ? this.at(key) : this.view
      return [...root?.querySelectorAll(selector(text)) ?? []].map(keyOf).join(' ')
    } catch {
      return 'bad'
    }
  }

  find_closest(key, text) {
    try {
      const found = this.at(key)?.closest(selector(text))
      return keyOf(this.view.contains(found) ? found : null)
    } catch {
      return -1
    }
  }

  is_there(key) { return !!this.at(key) }
  tag_of(key) { return { 'shui-select': 'select', 'shui-range': 'input' }[this.at(key)?.localName] ?? this.at(key)?.localName ?? '' }
  text_of(key) { return this.at(key)?.textContent ?? '' }
  has_attribute_of(key, name) { return !!this.at(key)?.hasAttribute(name) }

  attribute_of(key, name) {
    const element = this.at(key)
    return (element && originals.get(element)?.[name]) ?? element?.getAttribute(name) ?? ''
  }

  set_text_of(key, text) {
    const element = this.at(key)
    if (element && (element.textContent !== text || element.children.length)) {
      element.textContent = text
      this.changed(element)
    }
  }

  set_attribute_of(key, name, value) {
    const element = this.at(key)
    if (!element || /^(on.*|srcset)$/i.test(name)) return
    if (isLink(element, name)) return setLink(element, name, value, this.base)
    if (name === 'style') value = inlineStyle(value, this.base)
    element.setAttribute(name, value)
    if (name === 'value' && 'value' in element) element.value = value
    if (name === 'checked') element.checked = value !== 'false'
    this.changed(element, false)
  }

  remove_attribute_of(key, name) {
    const element = this.at(key)
    element?.removeAttribute(name)
    if (element && name === 'checked') element.checked = false
    if (element) this.changed(element, false)
  }

  set_class_of(key, name, on) {
    const element = this.at(key)
    if (!element || !name || /\s/.test(name) || element.classList.contains(name) === on) return
    element.classList.toggle(name, on)
    this.changed(element, false)
  }

  has_class_of(key, name) { return !!name && !!this.at(key)?.classList.contains(name) }

  set_style_of(key, name, value) {
    const element = this.at(key)
    if (!element) return
    const important = /!\s*important\s*$/i.test(value)
    element.style.setProperty(name, cssValue(name, value.replace(/!\s*important\s*$/i, ''), this.base), important ? 'important' : '')
    this.changed(element, false)
  }

  remove_style_of(key, name) {
    const element = this.at(key)
    element?.style.removeProperty(name)
    if (element) this.changed(element, false)
  }

  set_html_of(key, html, append) {
    const element = this.at(key)
    if (!element) return
    const template = document.createElement('template')
    template.innerHTML = html
    prepare(template.content, this.base)
    if (!append) element.replaceChildren()
    element.append(template.content)
    this.changed(element)
  }

  remove_element(key) {
    const element = this.at(key)
    const had = element?.contains(this.active())
    element?.remove()
    if (had) canvas.focus({ preventScroll: true })
  }

  value_of(key) {
    const element = this.at(key)
    if (element?.localName === 'shui-range') return String(range(element).value)
    if (element?.localName === 'shui-select') { const option = chosen(element); return option ? optionValue(option) : '' }
    return String(element?.value ?? '')
  }

  set_value_of(key, value) {
    const element = this.at(key)
    if (!element) return
    if (element.localName === 'shui-select') {
      const option = optionsOf(element).find(o => optionValue(o) === value)
      if (option) choose(element, option)
    } else {
      this.set_attribute_of(key, 'value', value)
    }
  }

  is_checked(key) { return !!this.at(key)?.checked }
  set_checked_of(key, on) { const element = this.at(key); if (element) element.checked = on }

  rect_of(key) {
    const element = this.at(key)
    if (!element) return '0 0 0 0'
    const r = this.local(element)
    return [r.x, r.y, r.width, r.height].join(' ')
  }

  scroll_to(key) { this.at(key)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }) }

  // The focus, called by Godot

  focused() { return keyOf(this.active()) }
  in_field() { return isField(this.active()) }
  can_focus(key) { return this.focusables().includes(this.at(key)) }
  focus_on(key) { const element = this.at(key); if (element) this.focus(element) }

  focus_first() {
    const all = this.focusables()
    if (!this.active() && all.length) this.focus(all.includes(this.last) ? this.last : this.first(all))
  }

  lose() {
    this.closeList()
    const had = this.active()
    if (had) {
      had.blur()
      canvas.focus({ preventScroll: true })
    }
  }

  /** False if there is nothing in that direction. */
  go(direction) {
    const slider = this.active()
    if (slider?.localName === 'shui-range' && (direction === 'left' || direction === 'right') && !isDisabled(slider)) {
      const { min, max, step, value, nearest } = range(slider)
      const sign = direction === 'left' ? -1 : 1
      const to = nearest(value + sign * Math.max(step, (max - min) / 20))
      this.setRange(slider, to === value ? nearest(value + sign * step) : to)
      return true
    }
    const all = this.focusables()
    const from = [this.active(), this.last].find(e => all.includes(e))
    const to = from ? this.neighbor(all, from, direction) ?? (this.active() ? null : from) : this.first(all)
    if (to) this.focus(to)
    return !!to || !!this.list
  }

  /** False if it would leave the page. */
  tab(back, around) {
    this.closeList()
    const all = this.focusables()
    const at = all.indexOf(this.active() ?? this.last)
    let next = at < 0 ? (back ? all.length : 0) : at + (back ? -1 : 1)
    if (around && !all[next]) next = back ? all.length - 1 : 0
    if (all[next]) this.focus(all[next])
    else this.last = null
    return !!all[next]
  }

  click_focused() {
    const element = this.active()
    if (element && !isField(element)) element.click()
  }

  list_is_open() { return !!this.list }
  close_list() { this.closeList() }

  // Inside

  at(key) {
    const element = elements.get(key)?.deref()
    return element && this.view.contains(element) ? element : null
  }

  active() {
    const element = this.host.shadowRoot.activeElement
    return element && this.view.contains(element) ? element : null
  }

  /** Where something is in the panel. */
  local(element) {
    const r = element.getBoundingClientRect()
    const a = this.point(r.left, r.top), b = this.point(r.right, r.bottom)
    return new DOMRect(a.x, a.y, b.x - a.x, b.y - a.y)
  }

  point(x, y) {
    const origin = overlay.getBoundingClientRect()
    return this.matrix.inverse().transformPoint(new DOMPoint((x - origin.x) / toCanvas, (y - origin.y) / toCanvas))
  }

  /** To be called when something in this element is new, or only the element itself. */
  changed(element = this.view, inside = true) {
    const at = name => inside ? [element, ...element.querySelectorAll(name)].filter(e => e.localName === name) : element.localName === name ? [element] : []
    for (const slider of at('shui-range')) {
      if (!slider.hasAttribute('tabindex')) slider.tabIndex = 0
      showRange(slider)
    }
    for (const select of at('shui-select')) {
      if (!select.hasAttribute('tabindex')) select.tabIndex = 0
      setUpSelect(select)
    }
    if (element === this.view || /^(html|body|style)$/.test(element.localName)) this.showRoot()
  }

  /** In a document, the background of the body is that of everything. */
  showRoot() {
    const html = this.view.querySelector('html'), body = this.view.querySelector('body')
    if (!html || !body) return
    this.host.style.setProperty('--shui-rem', getComputedStyle(html).fontSize)
    html.removeAttribute('shui-bare')
    body.removeAttribute('shui-bare')
    const isBare = style => style.backgroundImage === 'none' && /^(transparent|rgba\(.*, 0\))$/.test(style.backgroundColor)
    const from = isBare(getComputedStyle(html)) ? body : html
    const style = getComputedStyle(from)
    for (const name of ['Color', 'Image', 'Size', 'Position', 'Repeat', 'Origin', 'Clip']) this.back.style['background' + name] = style['background' + name]
    from.setAttribute('shui-bare', '')
  }

  focusables() {
    const shown = e => e.checkVisibility ? e.checkVisibility({ visibilityProperty: true }) : e.getClientRects().length > 0
    if (this.list) return optionsOf(this.list).filter(o => !isDisabled(o))
    const index = e => parseInt(e.getAttribute('tabindex')) || 0
    const all = [...this.view.querySelectorAll('a[href], button, input, textarea, summary, shui-select, shui-range, [tabindex]')]
      .filter(e => e.type !== 'hidden' && !isDisabled(e) && !e.closest('[inert]') && index(e) >= 0 && shown(e))
    return all.sort((a, b) => (index(a) || Infinity) - (index(b) || Infinity) || 0)
  }

  first(all) {
    const wants = this.view.querySelector('[shui-autofocus]')
    return all.includes(wants) ? wants : all[0]
  }

  focus(element) {
    if (!this.focusable) return
    element.focus({ preventScroll: true })
    if (isField(element)) try { element.setSelectionRange(element.value.length, element.value.length) } catch {}
    element.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }

  /** The nearest one in this direction, as in focus.rs. */
  neighbor(all, from, direction) {
    const turned = r => ({
      right: [r.left, r.right, r.top, r.bottom], left: [-r.right, -r.left, r.top, r.bottom],
      down: [r.top, r.bottom, r.left, r.right], up: [-r.bottom, -r.top, r.left, r.right],
    })[direction]
    const [start, end, low, high] = turned(this.local(from))
    const isCutOff = element => {
      const r = element.getBoundingClientRect()
      for (let e = element.parentElement; e && e !== this.view; e = e.parentElement) {
        if (e.contains(from) || getComputedStyle(e).overflow === 'visible') continue
        const view = e.getBoundingClientRect()
        if (r.left >= view.right || r.right <= view.left || r.top >= view.bottom || r.bottom <= view.top) return true
      }
      return false
    }
    let best = null
    for (const element of all) {
      const [s, e, l, h] = turned(this.local(element))
      if (element === from || s <= start + 0.5 || e <= end + 0.5 || isCutOff(element)) continue
      const aside = Math.max(l - high, low - h, 0)
      const score = [aside > 0 ? 1 : 0, Math.max(s - end, 0) + 2 * aside + 0.005 * Math.abs(l + h - low - high)]
      if (!best || score[0] < best.score[0] || (score[0] === best.score[0] && score[1] < best.score[1])) best = { element, score }
    }
    return best?.element
  }

  setRange(slider, value) {
    if (range(slider).value === value) return
    slider.setAttribute('value', value)
    showRange(slider)
    this.emit('input', keyOf(slider), String(value))
  }

  slide(x, y) {
    const r = this.local(this.slider)
    const knob = parseFloat(getComputedStyle(this.slider, '::after').width) || 0
    const at = (this.point(x, y).x - r.x - knob / 2) / Math.max(r.width - knob, 1)
    const { min, max, nearest } = range(this.slider)
    this.setRange(this.slider, nearest(min + (max - min) * Math.min(Math.max(at, 0), 1)))
  }

  openList(select) {
    this.list = select
    select.setAttribute('open', '')
    this.placeList()
    const option = chosen(select)
    if (option && this.focusable) this.focus(option)
  }

  placeList() {
    if (!this.view.contains(this.list)) {
      this.list = null
      return
    }
    const list = part(this.list, 'select-list')
    const rect = this.local(this.list)
    const width = this.host.offsetWidth, height = this.host.offsetHeight
    Object.assign(list.style, { maxHeight: '', minWidth: rect.width + 'px', left: '0px', top: '0px' })
    const zero = this.local(list)
    const above = rect.top, below = height - rect.bottom
    const up = zero.height > below && above > below
    const room = Math.max(Math.min(zero.height, up ? above : below), 0)
    if (room < zero.height) list.style.maxHeight = room + 'px'
    list.style.left = Math.max(Math.min(rect.left, width - zero.width), 0) - zero.x + 'px'
    list.style.top = (up ? rect.top - room : rect.bottom) - zero.y + 'px'
  }

  closeList() {
    const list = this.list
    if (!list) return
    this.list = null
    list.removeAttribute('open')
    if (this.view.contains(list) && this.hadFocusIn(list)) this.focus(list)
  }

  hadFocusIn(element) {
    return element.contains(this.active() ?? this.last)
  }

  clicked(target) {
    const select = target.closest('shui-select'), option = select && target.closest('option')
    if (option) {
      const isNew = chosen(select) !== option
      choose(select, option)
      this.closeList()
      if (isNew) this.emit('input', keyOf(select), optionValue(option))
    } else if (select && !target.closest('select-list')) {
      const wasOpen = this.list === select
      this.closeList()
      if (!wasOpen) this.openList(select)
    } else if (!select) {
      this.closeList()
    }
  }

  // Events

  target(event) {
    const element = event.composedPath().find(e => e instanceof Element)
    return element && element !== this.view && this.view.contains(element) ? element : null
  }

  pointerEvent(type, element, event) {
    const p = this.point(event.clientX, event.clientY)
    this.emit(type, keyOf(element), p.x, p.y, event.button ?? 0)
  }

  listen() {
    const on = (type, handle) => this.view.addEventListener(type, event => {
      const target = this.target(event)
      if (target) handle(event, target)
    })
    on('pointerdown', (event, target) => {
      event.target.releasePointerCapture?.(event.pointerId) // or a finger could not leave what it has touched
      this.pressed = true
      this.pointerEvent('pointerdown', target, event)
      const slider = target.closest('shui-range')
      if (slider && event.button === 0 && !isDisabled(slider)) {
        this.slider = slider
        slider.setPointerCapture(event.pointerId)
        this.slide(event.clientX, event.clientY)
      }
    })
    on('pointermove', event => { if (this.slider) this.slide(event.clientX, event.clientY) })
    on('mousedown', (event, target) => {
      if (this.focusable && isField(target)) return
      event.preventDefault()
      const wants = this.focusable && this.focusables().find(e => e.contains(target))
      if (wants) wants.focus({ preventScroll: true })
      else if (this.active() && !this.list) this.lose()
      if (!this.active()) canvas.focus({ preventScroll: true })
    })
    for (const type of ['click', 'dblclick']) {
      on(type, (event, target) => {
        if (target.closest('a')) event.preventDefault()
        const off = target.closest('shui-select, shui-range, option')
        if (off && isDisabled(off)) return
        this.pointerEvent(type, target, event)
        if (type === 'click') this.clicked(target)
      })
    }
    on('contextmenu', (event, target) => { event.preventDefault(); this.pointerEvent('contextmenu', target, event) })
    const crossing = (type, event, target) => {
      const other = event.relatedTarget
      const crossed = []
      for (let e = target; e && e !== this.view && !(other && e.contains(other)); e = e.parentElement) {
        if (e.localName !== 'html' && e.localName !== 'body') crossed.push(e)
      }
      if (type === 'mouseenter') crossed.reverse()
      for (const e of crossed) this.pointerEvent(type, e, event)
    }
    on('mouseover', (event, target) => crossing('mouseenter', event, target))
    on('mouseout', (event, target) => crossing('mouseleave', event, target))
    on('input', (event, target) => {
      this.emit('input', keyOf(target), target.type === 'checkbox' || target.type === 'radio' ? String(target.checked) : String(target.value ?? ''))
    })
    on('focusin', (event, target) => {
      if (!this.focusable) return this.lose()
      this.last = target
      this.emit('focus', keyOf(target))
    })
    on('focusout', (event, target) => this.emit('blur', keyOf(target)))
    on('keydown', (event, target) => {
      const named = /^(Tab|Escape)$/.test(event.key) || (target.localName === 'input' && /^Arrow(Up|Down)$/.test(event.key))
      if (isField(target) && (!named || event.isComposing)) {
        this.emit('keydown', keyOf(target), event.key, event.repeat, event.shiftKey, event.ctrlKey, event.altKey, event.metaKey)
      } else {
        toGame(event)
      }
    })
    on('keyup', event => toGame(event))
    on('auxclick', (event, target) => target.closest('a') && event.preventDefault())
    on('submit', event => event.preventDefault())
    on('dragstart', event => event.preventDefault())
    this.view.addEventListener('scroll', () => this.list && this.placeList(), true)
  }

  released(event) {
    this.slider = null
    if (!this.pressed) return
    this.pressed = false
    this.pointerEvent('pointerup', this.target(event) ?? this.view.querySelector('html'), event)
  }
}

/** Keys that Godot should have. It only hears those on the canvas. */
function toGame(event) {
  const { key, code, location, repeat, ctrlKey, shiftKey, altKey, metaKey } = event
  const copy = new KeyboardEvent(event.type, { key, code, location, repeat, ctrlKey, shiftKey, altKey, metaKey, cancelable: true })
  canvas.dispatchEvent(copy)
  // Godot decides what Enter and the like do.
  if (copy.defaultPrevented || /^(Tab|Escape|Enter| |Arrow.*)$/.test(key)) event.preventDefault()
}

const panelWithFocus = () => [...api.panels].find(p => p.active())

window.addEventListener('pointerup', event => { for (const panel of api.panels) panel.released(event) })
window.addEventListener('pointercancel', event => { for (const panel of api.panels) { panel.slider = null; panel.pressed = false } })
// Anything outside of a list closes it.
window.addEventListener('pointerdown', event => {
  for (const panel of api.panels) if (panel.list && !event.composedPath().includes(panel.host)) panel.closeList()
}, true)

const api = window.simpleHtmlUi = {
  panels: new Set(),
  answer: '',

  /** `read` is to put a file into `answer`. */
  start(read, css) {
    reader = read
    baseCss = css
    for (const [file, weight] of [['NotoSans-Regular.ttf', 400], ['NotoSans-Bold.ttf', 700]]) {
      addFont(`font-family: "Noto Sans"; font-weight: ${weight}; src: url("${urlOf('res://addons/simple_html_ui/web/' + file, 'res://')}")`)
    }
    fit()
    raise()
  },

  create(emit) {
    const panel = new Panel(emit)
    api.panels.add(panel)
    return panel
  },

  // For tests, and for the console of the browser

  find: text => [...api.panels].map(p => p.view.querySelector(selector(text))).find(e => e),

  color_at(x, y) {
    for (const panel of [...api.panels].sort((a, b) => b.host.style.zIndex - a.host.style.zIndex)) {
      for (const element of [...panel.view.querySelectorAll('*')].reverse().concat(panel.back)) {
        const r = element.getBoundingClientRect(), color = getComputedStyle(element).backgroundColor
        if (x >= r.left && x < r.right && y >= r.top && y < r.bottom && color !== 'rgba(0, 0, 0, 0)') return color
      }
    }
  },
}
})()
