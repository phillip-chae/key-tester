// End-to-end test of the web build in Chromium.
//
//   node --test tests/e2e/web.test.mjs            (serves dist/web)
//   WEB_DIR=path/to/build node --test tests/e2e/web.test.mjs
//   BASE_URL=http://localhost:8080/ node --test tests/e2e/web.test.mjs   (e.g. the Docker image)
//
// Needs the `playwright` package and its Chromium. The build is served with the
// Content-Security-Policy from packaging/web/nginx.conf, so a CSP violation fails
// the test. Storage is seeded and checked in the original app's localStorage format.

import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import path from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { chromium } = require('playwright')

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const webDir = path.resolve(process.env.WEB_DIR ?? path.join(root, 'dist/web'))
const nginxConf = await readFile(path.join(root, 'packaging/web/nginx.conf'), 'utf8')
const csp = nginxConf.match(/add_header Content-Security-Policy "([^"]+)"/)[1]

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm',
}

function serve() {
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost')
    const rel = url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1))
    const file = path.resolve(webDir, rel)
    if (!file.startsWith(webDir + path.sep)) {
      res.writeHead(403).end()
      return
    }
    try {
      const body = await readFile(file)
      res.writeHead(200, {
        'Content-Type': TYPES[path.extname(file)] ?? 'application/octet-stream',
        'Content-Security-Policy': csp,
      })
      res.end(body)
    } catch {
      res.writeHead(404).end()
    }
  })
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)))
}

// Window coordinates at 1280×860 with the sidebar open (same layout as the original).
const PAD = { x: 610, y: 455 }
const DARK_BUTTON = { x: 1195, y: 43 }
const NAV_KEYBOARD = { x: 140, y: 156 }
const KEY_A = { x: 430, y: 548 }
// Empty page background, clear of panels and their shadows.
const CANVAS_PROBE = { x: 1200, y: 600 }

const SEEDED_HISTORY = JSON.stringify([
  { id: 'ca5679fe-8a8a-4997-85cb-f3901e695f23', value: 231, date: 1796662000000 },
])

async function pixel(page, { x, y }) {
  const png = await page.screenshot({ clip: { x, y, width: 1, height: 1 } })
  // Decode the single pixel with the browser rather than pulling in a PNG library.
  return page.evaluate(async (b64) => {
    const img = new Image()
    img.src = 'data:image/png;base64,' + b64
    await img.decode()
    const c = new OffscreenCanvas(1, 1).getContext('2d')
    c.drawImage(img, 0, 0)
    return Array.from(c.getImageData(0, 0, 1, 1).data.slice(0, 3))
  }, png.toString('base64'))
}

test('web build: storage compatibility, routing, input and CSP', { timeout: 120_000 }, async () => {
  const server = process.env.BASE_URL ? null : await serve()
  const base = process.env.BASE_URL ?? `http://127.0.0.1:${server.address().port}/`
  const browser = await chromium.launch({
    args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  })
  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 860 }, deviceScaleFactor: 1 })
    await context.addInitScript(() => {
      window.__violations = []
      document.addEventListener('securitypolicyviolation', (e) =>
        window.__violations.push(`${e.violatedDirective} ${e.blockedURI}`),
      )
      // Registered before the app: a bubbling listener only sees keys the app let through.
      window.__keysSeen = []
      window.addEventListener('keydown', (e) => window.__keysSeen.push(e.code))
    })
    const page = await context.newPage()
    const problems = []
    page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
    page.on('console', (m) => m.type() === 'error' && problems.push(`console: ${m.text()}`))

    await page.goto(base)
    await page.evaluate((history) => {
      localStorage.clear()
      localStorage.setItem('keytester-theme', 'light')
      localStorage.setItem('keytester.sidebarOpen', 'true')
      localStorage.setItem('keytester.reactionTimer.history', history)
    }, SEEDED_HISTORY)

    // Unknown routes redirect to the first tool, as with the original's catch-all route.
    await page.goto(base + '#/no-such-page')
    await page.reload()
    await page.waitForTimeout(2000)
    assert.equal(new URL(page.url()).hash, '#/reaction-timer')
    assert.deepEqual(await pixel(page, CANVAS_PROBE), [245, 245, 247], 'light canvas')
    // Loading must not rewrite stored values.
    assert.equal(await page.evaluate(() => localStorage.getItem('keytester.reactionTimer.history')), SEEDED_HISTORY)

    // A full reaction run (mouse trigger): start, wait out the 2–5 s delay, react.
    await page.mouse.click(PAD.x, PAD.y)
    await page.waitForTimeout(5300)
    await page.mouse.click(PAD.x, PAD.y)
    await page.waitForTimeout(500)
    const history = JSON.parse(await page.evaluate(() => localStorage.getItem('keytester.reactionTimer.history')))
    assert.equal(history.length, 2, JSON.stringify(history))
    assert.deepEqual(history[0], JSON.parse(SEEDED_HISTORY)[0], 'existing entry kept as is')
    const entry = history[1]
    assert.deepEqual(Object.keys(entry), ['id', 'value', 'date'])
    assert.match(entry.id, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
    assert.ok(Number.isInteger(entry.value) && entry.value >= 0, `value ${entry.value}`)
    assert.ok(Math.abs(entry.date - Date.now()) < 60_000, `date ${entry.date}`)

    // Theme toggle writes the original key and value.
    await page.mouse.click(DARK_BUTTON.x, DARK_BUTTON.y)
    await page.waitForTimeout(800)
    assert.equal(await page.evaluate(() => localStorage.getItem('keytester-theme')), 'dark')
    assert.deepEqual(await pixel(page, CANVAS_PROBE), [0, 0, 0], 'dark canvas')

    // Sidebar navigation updates the hash.
    await page.mouse.click(NAV_KEYBOARD.x, NAV_KEYBOARD.y)
    await page.waitForTimeout(1200)
    assert.equal(new URL(page.url()).hash, '#/keyboard-tester')

    // The keyboard page takes every key (the original calls preventDefault) and lights it up.
    await page.evaluate(() => (window.__keysSeen.length = 0))
    await page.keyboard.down('KeyA')
    await page.waitForTimeout(400)
    const [r, g, b] = await pixel(page, KEY_A)
    assert.ok(g > 150 && r < 120 && b < 150, `held key is green, got ${[r, g, b]}`)
    await page.keyboard.up('KeyA')
    assert.deepEqual(await page.evaluate(() => window.__keysSeen), [], 'key consumed by the app')

    // Hash navigation from outside the app is followed.
    await page.evaluate(() => (location.hash = '#/click-speed'))
    await page.waitForTimeout(800)
    assert.equal(new URL(page.url()).hash, '#/click-speed')

    assert.deepEqual(await page.evaluate(() => window.__violations), [], 'CSP violations')
    assert.deepEqual(problems, [])
  } finally {
    await browser.close()
    server?.close()
  }
})
