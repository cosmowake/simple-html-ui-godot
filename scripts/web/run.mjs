// Runs a game that was exported for the web until it says how it went: node run.mjs <folder of the game>
import { open, serve, sleep } from './browser.mjs'

const server = await serve(process.argv[2])
const chrome = await open(server.url)
for (let i = 0; i < 240 && !chrome.logs.some(l => l.startsWith('GAME: ')); i++) await sleep(250)
const ok = chrome.logs.some(l => l.startsWith('GAME: OK')) && !chrome.logs.some(l => /EXCEPTION|SCRIPT ERROR|cannot load/.test(l))
console.log(ok ? 'GAME: OK' : chrome.logs.join('\n'))
await chrome.close()
server.close()
process.exit(ok ? 0 : 1)
