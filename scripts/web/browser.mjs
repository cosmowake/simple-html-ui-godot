// A static file server, and Chrome to open its pages in. Needs no packages.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'

const CHROME = process.env.CHROME ?? [
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/usr/bin/google-chrome', '/usr/bin/chromium',
].find(f => fs.existsSync(f))
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' }

export const sleep = ms => new Promise(done => setTimeout(done, ms))

export function serve(dir) {
  const server = http.createServer((request, response) => {
    const file = path.join(dir, path.normalize(decodeURIComponent(request.url.split('?')[0])).replace(/\/$/, '/index.html'))
    if (!fs.existsSync(file)) return response.writeHead(404).end()
    response.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' })
    fs.createReadStream(file).pipe(response)
  })
  return new Promise(done => server.listen(0, '127.0.0.1', () => done({ url: `http://127.0.0.1:${server.address().port}/`, close: () => server.close() })))
}

export async function open(url, { width = 1000, height = 700, scale = 1 } = {}) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'simple-html-ui-chrome-'))
  const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', '--no-first-run', '--no-default-browser-check',
    '--user-data-dir=' + profile, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] })
  const address = await new Promise((done, fail) => {
    let log = ''
    chrome.stderr.on('data', data => {
      log += data
      const found = log.match(/DevTools listening on (ws:\S+)/)
      if (found) done(found[1])
    })
    chrome.on('exit', () => fail(new Error('Chrome did not start: ' + log)))
  })
  const socket = new WebSocket(address)
  await new Promise(done => { socket.onopen = done })
  const waiting = new Map()
  const logs = []
  let count = 0, session
  const send = (method, params = {}) => new Promise((done, fail) => {
    waiting.set(++count, { done, fail, method })
    socket.send(JSON.stringify({ id: count, method, params, sessionId: session }))
  })
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message.id) {
      const { done, fail, method } = waiting.get(message.id)
      waiting.delete(message.id)
      message.error ? fail(new Error(`${method}: ${message.error.message}`)) : done(message.result)
    } else if (message.method === 'Runtime.consoleAPICalled') {
      logs.push(message.params.args.map(a => a.value ?? a.description).join(' '))
    } else if (message.method === 'Runtime.exceptionThrown') {
      logs.push('EXCEPTION ' + (message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text))
    }
  }
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' })
  session = (await send('Target.attachToTarget', { targetId, flatten: true })).sessionId
  await send('Runtime.enable')
  await send('Page.enable')
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: scale, mobile: false })
  await send('Emulation.setFocusEmulationEnabled', { enabled: true })
  await send('Page.navigate', { url })

  async function evaluate(expression) {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  const mouse = (type, x, y, more = {}) => send('Input.dispatchMouseEvent', { type, x, y, ...more })
  const NAMED = { Enter: ['Enter', 13, '\r'], Escape: ['Escape', 27], Tab: ['Tab', 9], Backspace: ['Backspace', 8], ArrowLeft: ['ArrowLeft', 37],
    ArrowUp: ['ArrowUp', 38], ArrowRight: ['ArrowRight', 39], ArrowDown: ['ArrowDown', 40], ' ': ['Space', 32, ' '] }
  async function key(name, modifiers = 0) {
    const [code, windowsVirtualKeyCode, text] = NAMED[name] ?? ['Key' + name.toUpperCase(), name.toUpperCase().charCodeAt(0), name]
    const event = { key: name, code, windowsVirtualKeyCode, modifiers }
    await send('Input.dispatchKeyEvent', { type: text && !(modifiers & ~8) ? 'keyDown' : 'rawKeyDown', text: modifiers & ~8 ? undefined : text, ...event })
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event })
  }
  return {
    logs, send, evaluate, mouse, key,
    move: (x, y, buttons = 0) => mouse('mouseMoved', x, y, { buttons, button: buttons ? 'left' : 'none' }),
    down: (x, y) => mouse('mousePressed', x, y, { button: 'left', buttons: 1, clickCount: 1 }),
    up: (x, y) => mouse('mouseReleased', x, y, { button: 'left', clickCount: 1 }),
    async type(text) { for (const c of text) await key(c) },
    async touch(x, y) {
      await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
      await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    },
    async shot(file) { fs.writeFileSync(file, Buffer.from((await send('Page.captureScreenshot')).data, 'base64')) },
    async close() {
      await Promise.race([send('Browser.close').catch(() => {}), sleep(2000)])
      chrome.kill()
      await sleep(200)
      fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5 })
    },
  }
}
