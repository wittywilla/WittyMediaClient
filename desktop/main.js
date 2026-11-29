// SPDX-License-Identifier: GPL-3.0-or-later
//
// WittyMediaClient - Apps that connect to a WittyMediaServer, for TV boxes, phones, tablets and desktops.
// Copyright (C) 2026 WittyWilla and contributors
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

// WittyMediaClient for Windows, macOS, Linux and FreeBSD: a window with two views, and no
// title bar of the system's. Ours is a local page, which on a Mac has the system's buttons on
// it. Below it, the content view shows the connect screen and then the server's web UI, which
// has no access to Node or to the app beyond reporting its theme colours and asking for Moonlight.
const { app, BaseWindow, Menu, WebContentsView, clipboard, dialog, ipcMain, net, powerMonitor, powerSaveBlocker, protocol, safeStorage, session, shell, systemPreferences } = require('electron')
const fs = require('fs')
const os = require('os')
const path = require('path')
const { normalizeAddress } = require('./connect/address.js')
const { judge, judgeMissing, signInFits, admit, fingerprintOf, newNonce } = require('./identity.js')
const guards = require('./guards.js')
const { startDiscovery } = require('./discover.js')
const moonlight = require('./moonlight.js')
const { createClientLog } = require('./clientlog.js')
const state = require('./state.js')
const servers = require('./servers.js')
const { signIns } = require('./signins.js')
const tv = require('./tv.js')
const playback = require('./playback.js')
const mac = require('./mac.js')
const p2p = require('./p2p.js')
const connectCode = require('./code.js')
const connectSteps = require('./connect/steps.js').create(require('./connect/connect-steps.json'))

const TITLE_BAR = 32
const CONNECT_PAGE = guards.CONNECT_PAGE
const BAR_PAGE = guards.BAR_PAGE
const TV_MENU_PAGE = guards.TV_MENU_PAGE
const STATUS_TIMEOUT_MS = 5000
// From away, the first answer can wait for a direct connection to be made through two routers.
const AWAY_TIMEOUT_MS = 25000
const AWAY_CONNECT_MS = 45000
const LEARN_AFTER_MS = 15 * 1000
const LEARN_EVERY_MS = 30 * 60 * 1000
const API = '/api/v1' // the contract: docs/CLIENT-API.md
const SESSION_COOKIE = 'wms_token'
const SESSION_DAYS = 90
const COLOUR = /^(#[0-9a-fA-F]{3,8}|rgba?\([\d\s.,%/]+\))$/
// The default theme's own, for the moments no server is deciding.
const BACKGROUND = '#0f1115'
const BAR_THEME = { bg: '#0f1115', fg: '#e8eaf0', border: 'transparent' }
const RESTART_GAP_MS = 10 * 1000
// On a TV: the whole screen from the start, no title bar, and the server's big screen mode.
const TV = tv.wanted(process.argv, process.env)
// FreeBSD's Electron is the system's own and starts this app from the outside, so it
// never counts as packaged. Being inside its archive is what says this is an installed copy.
const INSTALLED = app.isPackaged || __dirname.includes('.asar')
// This app's own version, from its package.json: app.getVersion() is Electron's when the app is started from a test.
const APP_VERSION = require('./package.json').version
// On a Mac, the system's window buttons and menu bar. A TV is the same everywhere.
const MAC = process.platform === 'darwin' && !TV

const stateFile = () => path.join(app.getPath('userData'), 'state.json')
let saved = {}
let win, bar, content, tvMenu, secure
let server = '' // the origin the content view may show
let lastServer = ''
let stopDiscovery = null
let foundNow = [] // what discovery last found, for Enter a code to ask
// What the connect screen last showed about each server, to hold it to that. One per address, so a
// late answer about one server never stands in for another chosen since.
const shown = new Map()
let pairing = null // a code on show for someone to approve: { url, at, secret, session }, and the secret stays here
// The connection to a server away from home, while there is one: { run, id, origin, port, deviceId }.
// `origin` is the address on this computer that the helper answers at (p2p.js).
let tunnel = null
let awayGivenUp = false // the person stopped waiting for a server to be reached from away
let learnTimer = null

const OS_NAMES = { win32: 'Windows', linux: 'Linux', darwin: 'macOS', freebsd: 'FreeBSD' }
const OS_NAME = OS_NAMES[process.platform] || process.platform
const DEVICE = `${OS_NAME} ${os.release()} ${process.arch}, Electron ${process.versions.electron}`

// The sign-in stays in the session's cookie, which no page script can read. Only
// the main process reads it here, to send this app's own reports to that server.
async function reportTarget() {
  if (!server) return null
  const origin = server
  const cookies = await session.defaultSession.cookies.get({ url: origin, name: SESSION_COOKIE })
  const token = cookies.length ? cookies[0].value : ''
  return token ? { origin, token } : null
}

async function postReport(to, body) {
  const res = await fetchJson(to.origin + API + '/logs/client', {
    method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${to.token}` }, body,
  })
  res.text().catch(() => {})
  return { status: res.status, retryAfter: res.headers.get('retry-after') }
}

// Only what the main process sees: the server's page reports its own errors.
const log = createClientLog({
  dir: path.join(app.getPath('userData'), 'logs'), app: 'WittyMediaClient desktop', version: app.getVersion(), device: DEVICE,
  target: reportTarget, post: postReport,
})

// Carrying on is safe here: a failed window or request is reported where it
// happens, and these are the ones nobody caught. A failed start ends the app below.
process.on('uncaughtException', (err) => log.noteError('error', 'crash', 'Uncaught error in the main process', err, { page: 'main process' }))
process.on('unhandledRejection', (err) => log.noteError('error', 'crash', 'Unhandled rejection in the main process', err, { page: 'main process' }))

function openLogs() {
  shell.openPath(log.dir)
    .then((problem) => { if (problem) log.info('app', `The logs folder could not be opened: ${problem}`) })
    .catch((err) => log.noteError('info', 'app', 'The logs folder could not be opened', err))
}

function copyDiagnostics() {
  clipboard.writeText(log.diagnostics([`Connected to a server: ${server ? 'yes' : 'no'}`]))
}

function showHelpMenu(at) {
  const { width, height } = win.getContentBounds()
  Menu.buildFromTemplate([
    ...(server ? [{ label: 'Manage servers…', click: manageServers }] : []),
    ...(awayState() ? [{ label: 'Away from home…', click: showAwaySettings }] : []),
    ...(server ? [{ type: 'separator' }] : []),
    { label: 'Open logs folder', click: openLogs },
    { label: 'Copy diagnostic info', click: copyDiagnostics },
    { type: 'separator' },
    { label: 'F6 moves between the page and this bar', enabled: false },
  ]).popup({ window: win, ...guards.menuPoint(at, width, height) })
}

// Everything that can go wrong with a view that the view can't report itself.
function watchContents(wc, name, recover) {
  // A page that keeps crashing doesn't get to do so in a tight loop.
  const mayRecover = guards.budget(1, RESTART_GAP_MS)
  wc.on('render-process-gone', (_e, details) => {
    if (details.reason === 'clean-exit') return
    log.error('crash', `The ${name} stopped: ${details.reason}, exit code ${details.exitCode}`, { page: name })
    if (mayRecover()) recover()
  })
  wc.on('unresponsive', () => log.warn('crash', `The ${name} stopped responding`, { page: name }))
  wc.on('responsive', () => log.info('crash', `The ${name} is responding again`, { page: name }))
  wc.on('preload-error', (_e, _preload, err) => log.noteError('error', 'crash', `The ${name} failed to prepare`, err, { page: name }))
}

const senderIs = (e, check) => { try { return check(e.senderFrame.url) } catch { return false } }
// The page the content view is meant to be showing, and not a frame inside it.
const fromContent = (e) => e.sender === content.webContents && e.senderFrame === e.sender.mainFrame
const fromConnect = (e) => fromContent(e) && senderIs(e, guards.isConnectUrl)
const fromBar = (e) => e.sender === bar.webContents
const fromServerPage = (e) => fromContent(e) && senderIs(e, (url) => server !== '' && new URL(url).origin === server)
const launchMoonlight = moonlight.launcher()

const mayOpenOutside = guards.budget()

function openOutside(url) {
  const address = guards.outsideAddress(url)
  if (!address) return
  if (!mayOpenOutside()) return log.warn('app', 'A page tried to open too many things outside the app')
  shell.openExternal(address).catch((err) => log.noteError('info', 'app', 'A link could not be opened', err))
}

const isF6 = (input) => input.type === 'keyDown' && input.key === 'F6' && !input.control && !input.alt && !input.shift && !input.meta

let windowButtons = true

function layout() {
  const { width, height } = win.getContentBounds()
  const full = TV || win.isFullScreen() || htmlFullScreen
  bar.setVisible(!full)
  if (MAC) {
    const buttons = mac.windowButtonsShown(!full, win.isFullScreen())
    if (buttons !== windowButtons) win.setWindowButtonVisibility(windowButtons = buttons)
  }
  bar.setBounds({ x: 0, y: 0, width, height: TITLE_BAR })
  const top = full ? 0 : TITLE_BAR
  content.setBounds({ x: 0, y: top, width, height: Math.max(0, height - top) })
  if (tvMenu) tvMenu.setBounds({ x: 0, y: 0, width, height })
}

// Back at the top of the app. A remote can't reach a title bar, and this is what's on it.
function openTvMenu() {
  if (!tvMenu) {
    tvMenu = new WebContentsView({ webPreferences: { ...secure, preload: path.join(__dirname, 'titlebar', 'preload.js') } })
    tvMenu.setBackgroundColor('#00000000')
    tvMenu.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
    tvMenu.webContents.on('will-navigate', (e) => e.preventDefault())
    watchContents(tvMenu.webContents, 'TV menu', () => closeTvMenu())
  }
  const details = { hasServer: Boolean(server), away: awayState() }
  const show = () => {
    // The page under it reads a controller too: what it makes of one is held back while the menu is open (preload.js).
    content.webContents.send('tv-menu-shown', true)
    tvMenu.webContents.focus()
    tvMenu.webContents.send('tv-menu-open', details)
  }
  // In the window first: a view that isn't in one never finishes loading, so the menu never opened the first time.
  win.contentView.addChildView(tvMenu)
  layout()
  // A menu whose page crashed would cover the window and answer nothing, Back included: it loads again.
  const crashed = tvMenu.webContents.isCrashed()
  if (tvMenu.webContents.getURL() && !tvMenu.webContents.isLoading() && !crashed) show()
  else if (!tvMenu.webContents.getURL() || crashed) {
    tvMenu.webContents.loadURL(TV_MENU_PAGE).then(show).catch((err) => {
      log.noteError('error', 'app', 'The TV menu could not be opened', err)
      closeTvMenu()
    })
  }
}

function closeTvMenu() {
  if (!tvMenu) return
  win.contentView.removeChildView(tvMenu)
  if (!tvMenu.webContents.isDestroyed()) tvMenu.webContents.send('tv-menu-closed')
  content.webContents.send('tv-menu-shown', false)
  content.webContents.focus()
}

let htmlFullScreen = false

function endDiscovery() {
  if (stopDiscovery) stopDiscovery()
  stopDiscovery = null
}

// A load that fails is reported by did-fail-load, which is where it gets dealt with.
const quietly = (loading) => loading.catch(() => {})

// What the app itself loads starts history afresh. Otherwise Back would walk from a
// server's first page to the connect screen, around everything that guards it.
let startedAfresh = false

function showConnect(query) {
  endDiscovery()
  clearTimeout(learnTimer)
  clearInterval(learnTimer)
  sayPath('')
  server = ''
  pairing = null
  startedAfresh = true
  bar.webContents.send('server', '')
  bar.webContents.send('theme', BAR_THEME)
  updateMenu()
  quietly(content.webContents.loadURL(query ? `${CONNECT_PAGE}?${new URLSearchParams(query)}` : CONNECT_PAGE))
}

function showServer(url) {
  endDiscovery()
  managing = ''
  server = new URL(url).origin
  lastServer = server
  shown.clear()
  pairing = null
  startedAfresh = true
  bar.webContents.send('server', url)
  updateMenu()
  quietly(content.webContents.loadURL(TV ? tv.tenFootAddress(url, tv.bigscreen(process.env)) : url))
  log.kick()
  // Reached from away, the title bar says how. Reached directly, the app learns the other way.
  sayPath(tunnel && server === tunnel.origin ? p2p.pathWords(tunnel.run.state) : '')
  learnSoon()
}

function saveState() {
  if (!state.save(stateFile(), saved)) log.warn('app', 'What the app remembers could not be saved')
}

// Requests the app itself makes. To the helper's address they carry its secret, as the
// pages' own requests do by cookie.
const viaTunnel = (url) => !!tunnel && String(url).startsWith(tunnel.origin + '/')
const fetchJson = (url, options = {}) => {
  const away = viaTunnel(url)
  const headers = away ? { ...(options.headers || {}), [p2p.HEADER]: tunnel.run.secret } : options.headers
  return net.fetch(url, { credentials: 'omit', redirect: 'error', signal: AbortSignal.timeout(away ? AWAY_TIMEOUT_MS : STATUS_TIMEOUT_MS), ...options, headers })
}

const postJson = (url, body) =>
  fetchJson(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })

// Has the server at this address proved it holds the key we remember for it?
// `at` is where to ask, when that isn't the address the server is remembered by.
async function identify(url, at = url) {
  const nonce = newNonce()
  try {
    const res = await postJson(at + API + '/identity', { nonce })
    if (res.status === 404) return { state: judgeMissing(url, saved.recent) }
    if (!res.ok) {
      // This device's own connection from away answered for the server: it found no way to carry the
      // request. Unreachable, in its own words, not a server that failed its check.
      if (p2p.isP2POrigin(at) && res.headers.get('x-witty-connect-error')) {
        const said = await guards.readJson(res).catch(() => null)
        log.warn('network', `The connection from away couldn't carry the identity check: ${res.status}`, { where: url })
        return { state: 'unreachable', why: guards.cleanMessage((said && said.error) || ''), reason: said && said.reason === 'public-relay-only' ? said.reason : '' }
      }
      log.warn('network', `The identity check was answered with ${res.status}`, { where: url })
      return { state: 'bad' }
    }
    const answer = await guards.readJson(res)
    const result = judge(answer, nonce, url, saved.recent)
    if (result === 'bad' || result === 'different') log.warn('network', `The server's identity check came back as ${result}`, { where: url })
    if (result === 'bad') return { state: 'bad' }
    return { state: result, serverId: answer.serverId, publicKey: answer.publicKey, fingerprint: fingerprintOf(answer.publicKey) }
  } catch (err) {
    log.noteError('warn', 'network', 'The identity check failed', err, { where: url })
    return { state: 'unreachable', why: guards.whyFailed(err) }
  }
}

// Asks an address whether it is a WittyMediaServer and who it says it is. In the main
// process, so no page's security rules decide the answer and no page sees more than the result.
async function check(url) {
  const away = p2p.isP2POrigin(url)
  const r = away ? { url } : normalizeAddress(url)
  if (r.error) return { error: r.error }
  let entry = entryFor(r.url)
  // A connection to some other server has no business staying open.
  if (tunnel && !(entry && entry.p2p && entry.p2p.id === tunnel.id)) closeTunnel()
  let at = r.url
  let first = away ? { error: 'unreachable' } : await statusOf(at)
  if (first.error === 'unreachable' && entry && entry.p2p) {
    // Not there: this device isn't at home. The other way to it, if it has one.
    const via = await reachFromAway(entry)
    if (via.error) return { error: away ? via.error : 'unreachable', check: via.check }
    at = via.origin
    entry = via.entry
    first = await statusOf(at)
  }
  if (first.error) return { error: first.error }
  const { fits, setupState } = await capabilitiesAt(at)
  if (fits !== 'ok') return { error: fits }
  const { data } = first
  const name = entry && away ? entry.url : r.url
  return {
    url: name, at, version: guards.cleanText(data.version, 40), name: guards.cleanName(data.brandName || data.name),
    brandLogo: guards.logoVersion(data.brandLogo), setupRequired: data.setupRequired === true, setupState, identity: await identify(name, at),
  }
}

// Whether the server there works with this app (guards.compatibility). Asked before anything is
// sent to it, so a server too old for this app is never signed in to.
async function compatibleAt(at) {
  return (await capabilitiesAt(at)).fits
}

// What /api/capabilities says that the app uses: whether the server fits (compatibleAt), and
// its setupState ('done', 'first-run' or 'post-update', docs/CLIENT-API.md "Post-update setup").
async function capabilitiesAt(at) {
  try {
    const res = await fetchJson(at + '/api/capabilities')
    // A server or its proxy that is restarting answers 5xx: that's not reached, not too old.
    if (res.status >= 500) {
      res.body?.cancel().catch(() => {})
      log.info('network', `A server could not say what it can do: ${res.status}`, { where: at })
      return { fits: 'unreachable', setupState: 'done' }
    }
    const caps = res.ok ? await guards.readJson(res) : (res.body?.cancel().catch(() => {}), null)
    const fits = guards.compatibility(caps, APP_VERSION)
    if (fits !== 'ok') log.info('network', `A server does not work with this app: ${fits}, API revision ${caps && Number.isInteger(caps.apiRevision) ? caps.apiRevision : 'none'}`, { where: at })
    return { fits, setupState: guards.setupState(caps) }
  } catch (err) {
    log.noteError('warn', 'network', 'A server could not be asked what it can do', err, { where: at })
    return { fits: guards.whyFailed(err), setupState: 'done' }
  }
}

// While a server waits for an admin to finish setting it up after an update: whether the person
// signed in to it on this computer is that admin. Only /api/me is asked, which such a server still answers.
async function signedInAdmin(at) {
  try {
    // The cookie is kept by the machine, not the port: one that is another server's there is never sent here.
    const { origin, hostname } = new URL(at)
    const owner = (saved.signedIn || {})[hostname]
    if (owner && owner !== origin) return false
    const [cookie] = await session.defaultSession.cookies.get({ url: at, name: SESSION_COOKIE })
    if (!cookie) return false
    const res = await fetchJson(at + API + '/me', { headers: { Authorization: `Bearer ${cookie.value}` } })
    const me = res.ok ? await guards.readJson(res) : (res.body?.cancel().catch(() => {}), null)
    return !!me && me.isAdmin === true
  } catch (err) {
    log.noteError('info', 'network', 'Whether this is an admin could not be asked', err, { where: at })
    return false
  }
}

async function statusOf(at) {
  try {
    const res = await fetchJson(at + '/api/status')
    const data = await guards.readJson(res)
    if (!data || data.name !== 'WittyMediaServer') {
      log.info('network', 'Something answered that is not a WittyMediaServer', { where: at })
      return { error: 'not-server' }
    }
    return { data }
  } catch (err) {
    log.noteError('warn', 'network', 'A server could not be reached', err, { where: at })
    return { error: guards.whyFailed(err) }
  }
}

// ---------------------------------------------------------------- from away, peer to peer

const keyFile = () => path.join(app.getPath('userData'), 'p2p-key.json')
const helperProgram = () => p2p.helperPath({ resourcesPath: process.resourcesPath, packaged: INSTALLED })
const entryFor = (url) => (saved.recent || []).find((s) => s.url === url)
// Lost at home: the saved server, so the connect screen can keep asking it and open it again once it answers.
// From away (or one never saved) it is only said: starting a connection every few seconds is heavy.
const lostQuery = (url) => {
  const entry = url && !viaTunnel(url + '/') && (entryFor(url) || entryFor(url + '/'))
  return { lost: entry ? entry.url : '1' }
}
const sayPath = (words) => { if (bar && !bar.webContents.isDestroyed()) bar.webContents.send('p2p', words) }

// This device's key, made the first time it is wanted.
async function deviceKey(program) {
  let key = p2p.loadKey(keyFile(), safeStorage)
  if (!key && p2p.keyLocked(keyFile(), safeStorage)) throw new Error("the system's store for secrets can't be opened right now")
  if (!key) {
    key = await p2p.makeKey(program)
    p2p.saveKey(keyFile(), safeStorage, key)
  }
  log.addSecret(key.key, true)
  return key
}

// Each open and close moves this on: a tunnel that finishes starting on an older turn isn't wanted.
let tunnelTurn = 0
function closeTunnel() {
  tunnelTurn++
  if (!tunnel) return
  const { run, origin } = tunnel
  tunnel = null
  run.stop()
  sayPath('')
  session.defaultSession.cookies.remove(origin, p2p.COOKIE).catch(() => {})
}

// What the app keeps about reaching a server from away. null forgets it.
function keepP2P(url, info) {
  const entry = entryFor(url)
  if (!entry) return
  const clean = info ? p2p.cleanInfo(info) : null
  if (JSON.stringify(entry.p2p || null) === JSON.stringify(clean)) return
  if (clean) entry.p2p = clean
  else delete entry.p2p
  saveState()
}

// One connection's id in the logs, the same as the server's: "p2p-" and the end of this device's peer ID.
function p2pSession(deviceId) {
  const id = String(deviceId || '').replace(/[^A-Za-z0-9\-_.:]/g, '')
  return id ? 'p2p-' + id.slice(-8) : ''
}

// Starts the helper for a server and waits for its address on this computer.
async function openTunnel(info) {
  closeTunnel()
  const turn = tunnelTurn
  const program = helperProgram()
  if (!program) {
    log.warn('p2p', 'The connection helper is not installed with this app')
    return { error: 'p2p-missing' }
  }
  let run, ready, key
  try {
    key = await deviceKey(program)
    run = new p2p.Tunnel(program, { key: key.key, serverId: info.id, hints: info.hints || [], port: info.port || 0 }, { log: (line) => log.info('p2p', line) })
    ready = await run.ready
    if (turn !== tunnelTurn) { run.stop(); return { error: 'stopped' } }
    log.addSecret(ready.secret)
    const origin = p2p.originFor(info.id, ready.port)
    // The secret every request to the helper must carry, where no page's script can read it.
    await session.defaultSession.cookies.set({ url: origin, name: p2p.COOKIE, value: ready.secret, httpOnly: true, sameSite: 'strict' })
    if (turn !== tunnelTurn) { run.stop(); return { error: 'stopped' } }
    tunnel = { run, id: info.id, origin, port: ready.port, deviceId: ready.deviceId }
  } catch (err) {
    if (run) run.stop()
    log.noteError('warn', 'p2p', 'The connection helper could not start', err, { session: p2pSession(key && key.deviceId) })
    return { error: 'p2p-failed' }
  }
  const mine = tunnel
  const logSession = p2pSession(mine.deviceId)
  let lastPath = ''
  const warned = {}
  run.on('state', (s) => {
    if (tunnel !== mine) return
    sayPath(server === mine.origin ? p2p.pathWords(s) : '')
    // A change of path: worth reporting only when it got worse, through a relay or gone.
    const path = s && s.path
    if (!path || path === lastPath || path === 'connecting') return
    const before = lastPath
    lastPath = path
    // Sent to the server at most once a minute for each path; the rest stays in the file.
    const worse = (path === 'offline' || path === 'relayed') && Date.now() - (warned[path] || 0) >= 60000
    if (worse) warned[path] = Date.now()
    log[worse ? 'warn' : 'info']('p2p', `The connection's path changed from ${before || 'nothing'} to ${path}`, { session: logSession })
  })
  run.on('addrs', (hints) => {
    if (tunnel !== mine || !hints.length) return
    const entry = (saved.recent || []).find((s) => s.p2p && s.p2p.id === mine.id)
    if (entry) keepP2P(entry.url, { ...entry.p2p, hints })
  })
  run.on('exit', (code) => {
    if (tunnel !== mine) return
    log.warn('p2p', `The connection helper stopped by itself (${code})`, { session: logSession })
    const showing = server === mine.origin
    closeTunnel()
    if (showing) showConnect({ lost: '1' })
  })
  return { ok: true }
}

// Reaches a remembered server the other way, and says where on this computer it answers.
// A server only ever reached like this is remembered by that address, which is renamed
// here if the port it had last time was taken.
async function reachFromAway(entry) {
  const run = connectSteps.run('saved server', entry.p2p.id)
  run.pass('read')
  run.note("the server's own address didn't answer, so it was looked for from away")
  if (!(tunnel && tunnel.id === entry.p2p.id)) {
    const opened = await openTunnel(entry.p2p)
    if (opened.error) return checkFailed(opened, run, opened.error === 'p2p-missing' ? connectSteps.of('p2p-missing', 'read') : connectSteps.classify('', opened.message || '', 'found', cleanText))
  }
  const mine = tunnel
  const st = await mine.run.whenConnected(AWAY_CONNECT_MS)
  if (tunnel !== mine) return { error: 'unreachable' } // given up on meanwhile
  if (!p2p.connected(st)) {
    log.warn('p2p', `The server was not reached from away: ${st.error || st.path}`, { session: p2pSession(mine.deviceId) })
    closeTunnel()
    return checkFailed({ error: 'p2p-failed' }, run, tunnelFailure(st, 'found'))
  }
  if (p2p.isP2POrigin(entry.url) && entry.url !== mine.origin) {
    if (saved.server === entry.url) saved.server = mine.origin
    entry.url = mine.origin
  }
  keepP2P(entry.url, { ...entry.p2p, port: mine.port })
  saveState()
  return { ok: true, origin: mine.origin, entry }
}

// The same server, reached another way, is the same sign-in. Only ever called once the
// server at the far end has proved it holds the key remembered for it.
async function carrySignIn(from, to) {
  if (from === to) return
  const jar = session.defaultSession.cookies
  if ((await jar.get({ url: to, name: SESSION_COOKIE })).length) return
  const [kept] = await jar.get({ url: from, name: SESSION_COOKIE })
  if (!kept) return
  await setSignIn(new URL(to).origin, kept.value, kept.expirationDate || Date.now() / 1000 + SESSION_DAYS * 86400)
}

// While a server is on screen and signed in: asks whether it takes connections from away,
// puts this device on its list if so, and keeps what is needed to find it again. This is
// how a device that was set up at home works when it leaves, with nothing done by hand.
async function learnP2P() {
  const origin = server
  const program = helperProgram()
  if (!origin || !program) return
  const entry = viaTunnel(origin + '/') ? (saved.recent || []).find((s) => s.p2p && s.p2p.id === tunnel.id) : entryFor(origin)
  if (!entry || entry.awayOff) return
  try {
    const to = await reportTarget()
    if (!to || to.origin !== origin) return // not signed in yet: asked again later
    const key = await deviceKey(program)
    const auth = { Authorization: `Bearer ${to.token}` }
    const res = await fetchJson(`${origin}${API}/p2p?device=${encodeURIComponent(key.deviceId)}`, { headers: auth })
    const info = await guards.readJson(res)
    if (server !== origin) return
    if (!res.ok || !info || info.enabled !== true || !p2p.validId(info.serverId)) {
      if (res.ok && info && info.enabled === false && !viaTunnel(origin + '/')) keepP2P(entry.url, null)
      return
    }
    if (info.enrolled !== true) {
      const added = await fetchJson(`${origin}${API}/p2p/devices`, {
        method: 'POST', headers: { ...auth, 'Content-Type': 'application/json' },
        body: JSON.stringify({ id: key.deviceId, name: deviceName(), platform: OS_NAME }),
      })
      added.body?.cancel().catch(() => {})
      if (!added.ok) { log.info('p2p', `The server did not add this device to its list: ${added.status}`, { where: origin }); return }
      log.info('p2p', 'This device can now reach its server from away', { where: origin })
    }
    keepP2P(entry.url, { id: info.serverId, hints: p2p.cleanHints(info.addrs).filter((a) => !a.startsWith('/ip4/127.') && !a.startsWith('/ip6/::1/')), port: entry.p2p && entry.p2p.port })
  } catch (err) {
    log.noteError('info', 'p2p', 'Asking the server about connections from away failed', err, { where: origin })
  }
}

function learnSoon() {
  clearTimeout(learnTimer)
  clearInterval(learnTimer)
  learnTimer = setTimeout(() => {
    learnP2P()
    learnTimer = setInterval(learnP2P, LEARN_EVERY_MS)
  }, LEARN_AFTER_MS)
}

// The connection check: a connection from away that failed says which step and what to do, on the connect screen
// (connect.js, checkScreen) instead of only a line of words. The last one is kept for the page to ask for.
let lastCheck = null
const cleanText = (text) => log.clean(text)

// The join going on now, for the connecting screen (connect.js, connectingScreen): its run, ticked off as it goes, and
// read by the page a few times a second. Cancel marks it cancelled: it stops at its next step, keeps nothing and opens
// nothing, and the connection it opened is closed.
let joining = null
function startJoining(kind, serverId) {
  joining = { run: connectSteps.run(kind, serverId), serverId: serverId || '', tunnel: null }
  return joining
}
const cancelled = (j) => j !== joining || j.cancelled
function joinProgress() {
  if (!joining) return null
  const p = joining.run.progress()
  const known = joining.serverId && (saved.recent || []).find((s) => s.p2p && s.p2p.id === joining.serverId)
  return {
    name: p.name || (known && known.name) || '', logo: known && known.logo ? known.logo.data : '',
    steps: p.steps, step: p.step, doing: p.doing, clock: p.clock, slow: p.slow, failure: p.failure,
  }
}
function cancelJoining() {
  const j = joining
  if (!j) return
  j.cancelled = true
  j.run.cancelled = true
  j.run.note('cancelled')
  codeTurn++
  if (j.tunnel && tunnel === j.tunnel) closeTunnel()
  joining = null
}
function checkFailed(result, run, failure) {
  run.fail(failure)
  log.warn('p2p', `Connecting from away failed at ${run.failure.step}: ${run.failure.code}`)
  lastCheck = run.view(`WittyMediaClient desktop ${app.getVersion()}`, DEVICE, cleanText)
  return { ...result, check: lastCheck }
}
// Why the helper didn't connect, at the step it was on.
const tunnelFailure = (st, step) => connectSteps.classify(st && !st.error ? 'timeout' : '', (st && st.error) || '', step, cleanText)

// An invite link, pasted on the connect screen: finds the server, shows it the invite,
// which puts this device on its list, and signs in with the code that comes back. A failure says
// which step it was (connect.js fills {why} with the connection's own words): the invite
// (join-invite), reaching the server after it took this device (join-connect), the server proving
// who it is (identity), or the invite refused (in the server's own words).
async function joinByInvite(link) {
  pairing = null
  await finishForgetting()
  const invite = p2p.parseInvite(link)
  if (!invite) return { error: 'invite' }
  const j = startJoining('invite', invite.serverId)
  const run = j.run
  run.named(invite.name)
  // A QR code from a 0.8.5 server's Connect a device also holds the web address its page was opened at
  // and the code beside it. At home that is asked first, as Enter a code does, with no connection from
  // away (in Docker it's the only way a device at home finds the server); away, it doesn't answer, and
  // the invite goes peer to peer.
  log.addSecret(invite.secret)
  if (invite.home && invite.code) {
    log.addSecret(invite.code)
    const atHome = await codeAtHome(invite.home, invite.code, j)
    if (cancelled(j)) return { error: 'stopped' }
    if (atHome) return atHome
  }
  run.pass('read')
  run.note(`looking for the server, with ${(invite.hints || []).length} addresses from the invite`)
  const opened = await openTunnel({ id: invite.serverId, hints: invite.hints })
  if (cancelled(j)) { if (!opened.error) closeTunnel(); return { error: 'stopped' } }
  if (opened.error) return checkFailed(opened, run, opened.error === 'p2p-missing' ? connectSteps.of('p2p-missing', 'read') : connectSteps.classify('', opened.message || '', 'found', cleanText))
  const mine = tunnel
  j.tunnel = mine
  // Shown at once: the helper waits for this device's own connection, and when that can't get through
  // (the server's only way in is its own WittyRelay, which admits only listed devices), shows the invite
  // with the invite's own key instead, which the server lists with its relay while the invite is open.
  const answer = await mine.run.enrol(invite.secret, deviceName(), OS_NAME)
  if (tunnel !== mine) return { error: 'p2p-failed' }
  if (!answer.ok) {
    log.warn('p2p', `The invite was refused: ${answer.reason || answer.error}`)
    closeTunnel()
    // A reason is the server's answer, so it was found and reached; without one the invite never got there.
    if (answer.reason) { run.pass('found'); run.pass('secure') }
    const failure = connectSteps.classify(answer.reason, answer.error, answer.reason ? 'signin' : 'found', cleanText)
    return checkFailed(answer.reason
      ? { error: 'invite-refused', message: guards.cleanMessage(answer.error) }
      : { error: 'join-invite', why: guards.cleanMessage(answer.error || '') }, run, failure)
  }
  run.pass('found')
  run.note('the server took the invite')
  // Listed now: this device's own key gets through, the relay having been told.
  const st = await mine.run.whenConnected(AWAY_CONNECT_MS + 15000)
  if (tunnel !== mine) return { error: 'p2p-failed' }
  if (!p2p.connected(st)) {
    closeTunnel()
    return checkFailed({ error: 'join-connect', why: guards.cleanMessage((st && st.error) || '') }, run, tunnelFailure(st, 'secure'))
  }
  run.pass('secure')
  return finishJoining(mine, { id: invite.serverId, hints: invite.hints }, answer, invite.name, 'the invite', run)
}

// The QR code's address at home and its code: the server there proves who it is, then that it made
// the code (code.js), and signs this device in. null when nothing answers there (away from home).
async function codeAtHome(home, code, j) {
  const r = normalizeAddress(home)
  if (r.error) return null
  const identity = await identify(r.url)
  if (identity.state === 'unreachable') return null
  if (j) j.run.note('the address at home in the QR code answered')
  if (!identity.publicKey || identity.state === 'bad' || identity.state === 'different') return { error: 'identity' }
  const post = async (path, body) => {
    const res = await postJson(r.url + API + path, body)
    return { status: res.status, data: await guards.readJson(res).catch(() => null) }
  }
  let answer
  try {
    answer = await connectCode.askServer({ post, identityKey: identity.publicKey, keys: connectCode.derive(code), device: deviceName(), platform: OS_NAME })
  } catch (err) {
    log.noteError('info', 'network', 'The address in a QR code could not be asked about its code', err, { where: r.url })
    return null
  }
  if (answer.here === false) return answer.restarted !== undefined ? { error: 'code-used', message: guards.cleanMessage(answer.restarted) } : { error: 'code-used' }
  if (answer.error === 'liar') {
    log.warn('network', 'A server answered about a code without proving it made it, and was told nothing', { where: r.url })
    return { error: 'code-liar' }
  }
  if (!answer.ok) return { error: 'code-refused', message: guards.cleanMessage(answer.message || '') }
  if (!guards.validToken(answer.token)) return { error: 'code-used' }
  if (j) {
    if (cancelled(j)) return null
    for (const step of connectSteps.ORDER) j.run.pass(step)
  }
  log.info('network', 'A QR code signed this device in at home', { where: r.url })
  return keepSignIn({ url: r.url, at: r.url, name: guards.cleanName(answer.name), identity }, answer.token)
}

// After the server has put this device on its list, by an invite or a code: who it is, proved
// (the key it shows now is the one remembered from here on), signed in with the code that came
// back, remembered, and opened.
async function finishJoining(mine, where, answer, offeredName, how, run) {
  const known = (saved.recent || []).find((s) => s.p2p && s.p2p.id === where.id)
  const name = known ? known.url : mine.origin
  const identity = await identify(name, mine.origin)
  if (!['new', 'same', 'none'].includes(identity.state)) {
    closeTunnel()
    // Not reached through the connection (it found no way to carry requests): that step, in its words.
    const result = identity.state === 'unreachable' ? { error: 'join-connect', why: identity.why || '' } : { error: 'identity' }
    if (!run) return result
    run.note(`the server didn't prove itself over the connection: ${identity.state}`)
    return checkFailed(result, run,
      identity.state === 'unreachable' ? connectSteps.classify(identity.reason || 'slow-path', identity.why || '', 'secure', cleanText) : connectSteps.of('identity-bad', 'signin'))
  }
  const info = { id: where.id, hints: where.hints, port: mine.port }
  const pinned = identity.publicKey && (saved.recent || []).find((s) => s.publicKey === identity.publicKey)
  const url = pinned ? pinned.url : name
  if (run) {
    run.named(answer.serverName || offeredName || (pinned && pinned.name))
    // Cancelled meanwhile: nothing is kept or opened.
    if (run.cancelled) { closeTunnel(); return { error: 'stopped' } }
  }
  try {
    if (answer.code) {
      const res = await postJson(mine.origin + API + '/pair/redeem', { code: answer.code, device: deviceName(), platform: OS_NAME })
      const data = await guards.readJson(res)
      if (res.ok && data && guards.validToken(data.token)) {
        log.addSecret(data.token)
        await setSignIn(mine.origin, data.token, Date.now() / 1000 + SESSION_DAYS * 86400)
      } else {
        log.warn('p2p', `The sign-in code that came with ${how} was refused: ${res.status}`) // they sign in by hand
      }
    }
  } catch (err) {
    log.noteError('warn', 'p2p', `Signing in after ${how} failed`, err)
  }
  saved = state.remember(saved, {
    url, name: guards.cleanName(answer.serverName || offeredName || (pinned && pinned.name)),
    serverId: identity.serverId, publicKey: identity.publicKey, fingerprint: identity.fingerprint, p2p: info, lastSeen: Date.now(),
  })
  saveState()
  showServer(mine.origin)
  return { ok: true }
}

// What the From away screen says for the server in use: how it is reached now, whether this
// device is on its list, and the end of the name the list shows for it.
async function awayInfo() {
  const available = !!helperProgram()
  // On the From away screen the page in use is this one, so it is the server being managed.
  const viaTunnelNow = tunnel ? (saved.recent || []).find((s) => s.p2p && s.p2p.id === tunnel.id) : null
  const entry = server ? entryInUse() : managing ? (viaTunnelNow && [viaTunnelNow.url, tunnel.origin].includes(managing) ? viaTunnelNow : entryFor(managing)) : null
  if (!entry) return { available, server: false }
  const away = !!tunnel && (server ? server === tunnel.origin : entry === viaTunnelNow)
  const key = p2p.loadKey(keyFile(), safeStorage)
  return {
    available, server: true, name: entry.name || '',
    now: away ? (p2p.pathWords(tunnel.run.state) || 'Private connection') : 'home',
    state: entry.awayOff ? 'off' : entry.p2p ? 'ready' : 'not-set-up',
    device: entry.p2p && key ? `${deviceName()} · …${key.deviceId.slice(-6)}` : '',
  }
}

// The From away screen, opened from Help while a server is in use; Back returns to it.
function showAwaySettings() {
  if (!server || !saved.server) return
  managing = saved.server
  showConnect({ 'from-away': '1' })
}

// Stop or Connect again, chosen on the From away screen: back to the server, then as from the
// menu, so what each does is the same wherever it was chosen.
async function awayChoice(stop) {
  await backFromManaging()
  if (!server) return
  if (stop) await stopAway()
  else await startAway()
}

// Takes this device off the server's list, and forgets how to reach it from away.
async function forgetP2P(to) {
  const entry = tunnel ? (saved.recent || []).find((s) => s.p2p && s.p2p.id === tunnel.id) : entryFor(server)
  if (!entry || !entry.p2p) return
  const key = p2p.loadKey(keyFile(), safeStorage)
  keepP2P(entry.url, null)
  if (!to || !key) return
  try {
    const res = await fetchJson(`${to.origin}${API}/p2p/devices/${encodeURIComponent(key.deviceId)}`, { method: 'DELETE', headers: { Authorization: `Bearer ${to.token}` } })
    res.body?.cancel().catch(() => {})
  } catch (err) {
    log.noteError('info', 'p2p', 'This device could not be taken off the server\'s list', err)
  }
}

// What the connect screen gets to know, which it then shows to the person. Whatever the screen
// does next, a code it was showing for someone to approve no longer counts.
async function probe(url) {
  pairing = null
  await finishForgetting() // a server removed a moment ago and chosen again starts from nothing
  const found = await check(url)
  if (found.error) return { error: found.error }
  const { identity } = found
  // What a server says about itself only counts once it has proved who it is.
  const logo = identity.state === 'new' || identity.state === 'same' ? await logoOf(found.url, found.brandLogo, found.at) : null
  shown.set(found.url, { url: found.url, state: identity.state, publicKey: identity.publicKey || '', logo })
  // Just updated, and waiting for an admin: who is signed in here decides what the page offers.
  const updating = found.setupState === 'post-update' && (identity.state === 'same' || identity.state === 'none')
    ? { admin: await signedInAdmin(found.at), finishAt: guards.serverPage(found.url, '/setup/update', '/setup/update') }
    : null
  return {
    ok: true, url: found.url, version: found.version, name: found.name, setupRequired: found.setupRequired, updating,
    logo: logo ? logo.data : '', identity: { state: identity.state, fingerprint: identity.fingerprint || '', old: identity.state === 'different' ? oldEntryFor(found.url, identity) : '' },
  }
}

// The remembered server that this one, with another key, is answering in place of.
function oldEntryFor(url, identity) {
  const old = (saved.recent || []).find((s) => s.url === url) || (saved.recent || []).find((s) => s.serverId && s.serverId === identity.serverId)
  return old ? old.url : ''
}

// A server's own logo, fetched here because the connect page loads no pictures from anywhere,
// and kept with the saved server by its version, so it's only fetched again when it changes.
async function logoOf(url, version, at = url) {
  if (!version) return null
  const kept = (saved.recent || []).find((s) => s.url === url && s.logo && s.logo.version === version)
  if (kept) return kept.logo
  try {
    const res = await fetchJson(`${at}/api/branding/logo?v=${encodeURIComponent(version)}`)
    const type = guards.logoType(res.headers.get('content-type'))
    if (!res.ok || !type) {
      res.body?.cancel().catch(() => {})
      log.info('network', `The server's logo was answered with ${res.status} ${type || 'and no picture'}`, { where: url })
      return null
    }
    const bytes = await guards.readBytes(res, guards.MAX_LOGO_BYTES)
    return { version, data: `data:${type};base64,${bytes.toString('base64')}` }
  } catch (err) {
    log.noteError('info', 'network', "The server's logo could not be fetched", err, { where: url })
    return null
  }
}

// The logo the person was shown with this server, to keep with it.
const shownLogo = (url) => (shown.has(url) ? shown.get(url).logo : undefined)

// Asks the server again, and holds the answer to what the person was shown.
async function admitted(url, trust) {
  const found = await check(url)
  if (found.error) return found
  const verdict = admit(found.url, found.identity, shown.get(found.url) || null, trust)
  if (verdict === 'ok') return found
  log.warn('network', `A server was not let in: ${verdict}`, { where: found.url })
  return { error: { changed: 'changed', refused: 'identity', unreachable: 'unreachable' }[verdict] }
}

// Whose sign-in the one cookie on each machine is, when two servers share it (signins.js).
const signIn = signIns({
  // Electron's session only exists once the app is ready, so it is looked up each time.
  jar: {
    get: (q) => session.defaultSession.cookies.get(q),
    set: (c) => session.defaultSession.cookies.set(c),
    remove: (url, n) => session.defaultSession.cookies.remove(url, n),
  },
  name: SESSION_COOKIE,
  owners: () => saved.signedIn || {},
  setOwners: (list) => { saved.signedIn = list; saveState() },
})
const setSignIn = (origin, value, expirationDate) => signIn.set(origin, value, expirationDate)

// Sign-ins made for the old key must never reach whoever holds the new one.
async function forgetSignIn(url) {
  const { origin } = new URL(url)
  signIn.forget(origin)
  await session.defaultSession.cookies.remove(origin, SESSION_COOKIE)
  await session.defaultSession.clearStorageData({ origin, storages: ['cookies', 'localstorage'] })
}

// `at` is where it is reached, when that isn't the address it is remembered by: a sign-in
// kept for either goes when it no longer fits, and one that fits is good at both.
async function dropUnfitSignIn(url, identity, at = url) {
  await signIn.takeTurn(new URL(at).origin)
  if (!signInFits(url, identity, saved.recent)) {
    await forgetSignIn(url)
    if (at !== url) await session.defaultSession.cookies.remove(at, SESSION_COOKIE)
  } else if (at !== url) {
    await carrySignIn(url, at)
  }
}

// The server has just proved who it is: that is when it was last reached. One that proves a key
// remembered at another address is the same server, moved: its entry follows it, its sign-in
// comes along, and nothing is left behind at the old address.
async function rememberServer(url, name, identity, logo) {
  const now = { url, serverId: identity.serverId, publicKey: identity.publicKey }
  const moved = (saved.recent || []).filter((s) => s.url !== url && servers.sameServer(s, now))
  saved = state.remember(saved, { url, name, serverId: identity.serverId, publicKey: identity.publicKey, fingerprint: identity.fingerprint, logo, lastSeen: Date.now() })
  saveState()
  for (const old of moved) {
    try {
      if (old.publicKey && old.publicKey === identity.publicKey) await carrySignIn(old.url, url)
      await clearOrigin(old.url, !(saved.recent || []).some((s) => new URL(s.url).hostname === new URL(old.url).hostname))
      log.info('app', 'A remembered server answered at a new address, and its entry moved with it', { where: url })
    } catch (err) {
      log.noteError('warn', 'app', 'What was kept for a server\'s old address could not be cleared', err, { where: old.url })
    }
  }
}

// ---------------------------------------------------------------- forgetting servers

// How long a removal can be taken back. Until then nothing but the list has changed.
const UNDO_MS = 8000
let undoable = null // { taken, timer }: the removal that Undo would put back
let finishing = Promise.resolve()

// Everything the browser session holds for one address: storage, service workers and cache, and
// its cookies, unless another remembered server on the same machine shares them (servers.js).
const STORAGES = ['filesystem', 'indexdb', 'localstorage', 'shadercache', 'websql', 'serviceworkers', 'cachestorage']
const DATA_TYPES = ['cache', 'cacheStorage', 'fileSystems', 'indexedDB', 'localStorage', 'serviceWorkers', 'webSQL', 'backgroundFetch']
async function clearOrigin(origin, cookies = true) {
  const ses = session.defaultSession
  if (cookies) for (const cookie of await ses.cookies.get({ url: origin })) await ses.cookies.remove(origin, cookie.name)
  await ses.clearStorageData({ origin, storages: STORAGES })
  // The HTTP cache for that address too, where this Electron can clear it for one address.
  if (typeof ses.clearData === 'function') await ses.clearData({ origins: [origin], dataTypes: DATA_TYPES }).catch(() => {})
}

const forgetDeps = {
  p2pOrigin: p2p.originFor,
  clearOrigin,
  tokenAt: async (origin) => {
    const [kept] = await session.defaultSession.cookies.get({ url: origin, name: SESSION_COOKIE })
    return kept ? kept.value : ''
  },
  signOut: async (origin, token) => {
    const res = await fetchJson(origin + API + '/logout', {
      method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` }, body: '{}', signal: AbortSignal.timeout(servers.SIGN_OUT_TIMEOUT_MS),
    })
    res.body?.cancel().catch(() => {})
  },
  revokeDevice: async (origin, token) => {
    const key = p2p.loadKey(keyFile(), safeStorage)
    if (!key) return
    const res = await fetchJson(`${origin}${API}/p2p/devices/${encodeURIComponent(key.deviceId)}`, {
      method: 'DELETE', headers: { Authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(servers.SIGN_OUT_TIMEOUT_MS),
    })
    res.body?.cancel().catch(() => {})
  },
  closeTunnel: (id) => { if (tunnel && tunnel.id === id) closeTunnel() },
  forgetDeviceKey: () => p2p.forgetKey(keyFile()),
}

// Takes servers off the list. What is kept for them goes when the time to undo is over, when
// anything is connected to, or the next time the app starts, whichever is first.
function forgetServers(urls) {
  const wanted = (Array.isArray(urls) ? urls : []).filter((u) => typeof u === 'string').slice(0, state.MAX_RECENT)
  finishForgetting() // an earlier removal can no longer be undone
  const { state: next, taken } = servers.takeOut(saved, wanted)
  if (!taken.length) return { ok: true, removed: [] }
  saved = next
  // The server in use went with them: the app no longer opens it, unless Undo puts it back.
  const inUse = saved.server && taken.some((t) => servers.originsOf(t.entry, p2p.originFor).includes(new URL(saved.server).origin) || t.entry.url === saved.server) ? saved.server : ''
  if (inUse) saved.server = ''
  saveState()
  log.info('app', `${taken.length === 1 ? 'A server was' : `${taken.length} servers were`} removed from this computer${inUse ? ', the one in use among them' : ''}`)
  undoable = { taken, inUse, timer: setTimeout(finishForgetting, UNDO_MS) }
  return { ok: true, removed: taken.map((t) => t.entry.url), undoMs: UNDO_MS }
}

function undoForget() {
  if (!undoable) return { ok: false }
  clearTimeout(undoable.timer)
  saved = servers.putBack(saved, undoable.taken)
  if (undoable.inUse && !saved.server) saved.server = undoable.inUse
  undoable = null
  saveState()
  return { ok: true }
}

// One at a time, each after the last, and answers when nothing is left waiting.
function finishForgetting() {
  if (undoable) clearTimeout(undoable.timer)
  undoable = null
  // Only what is waiting now: a removal made after this one keeps its own time to be undone.
  const batch = [...(saved.forgetting || [])]
  finishing = finishing.then(async () => {
    for (const entry of batch) {
      if (!(saved.forgetting || []).includes(entry)) continue
      try {
        const done = await servers.forget(entry, saved.recent, forgetDeps)
        if (done.failed.length) log.warn('app', 'Some of what was kept for a removed server could not be cleared', { where: entry.url })
      } catch (err) {
        log.noteError('warn', 'app', 'A removed server could not be forgotten completely', err, { where: entry.url })
      }
      const left = (saved.forgetting || []).filter((s) => s !== entry)
      if (left.length) saved.forgetting = left
      else delete saved.forgetting
      saveState()
    }
  })
  return finishing
}

// A list that had one server twice was made one entry each when it was read: what was kept for
// the addresses that went has no entry to belong to any more.
async function clearMergedAway() {
  for (const url of saved.merged || []) {
    if ((saved.recent || []).some((s) => servers.originsOf(s, p2p.originFor).includes(url))) continue
    await clearOrigin(url, !(saved.recent || []).some((s) => new URL(s.url).hostname === new URL(url).hostname)).catch((err) => log.noteError('warn', 'app', 'What was kept for a duplicate entry could not be cleared', err, { where: url }))
  }
  if ((saved.merged || []).length) {
    log.info('app', `The list of servers had the same server more than once: ${saved.merged.length} duplicate entries were merged`)
    saveState()
  }
}

const dayOf = (s, now) => servers.daysSince(s, now)
function recentForPage() {
  const now = Date.now()
  return (saved.recent || []).map((s) => ({
    url: s.url, name: s.name, logo: s.logo ? s.logo.data : '', id: s.serverId || '', days: dayOf(s, now), stale: servers.isStale(s, now),
    // Reached from away: peer to peer, and only that way when it has no address of its own.
    away: !!s.p2p && !s.awayOff, awayOnly: !!s.p2p && p2p.isP2POrigin(s.url),
  }))
}

// Goes to a server someone chose, without a code: they sign in on its own page.
async function openServer(request) {
  pairing = null
  const found = await admitted(String(request && request.url), request && request.trust === true)
  if (found.error) return { error: found.error }
  try {
    await dropUnfitSignIn(found.url, found.identity, found.at)
  } catch (err) {
    log.noteError('warn', 'app', 'An old sign-in could not be forgotten', err, { where: found.url })
    return { error: 'identity' }
  }
  await rememberServer(found.url, found.name, found.identity, shownLogo(found.url))
  showServer(found.at)
  return { ok: true }
}

// An admin finishing a server's setup after an update: its own page for that, /setup/update, in the
// server view. Only for a server that has just proved who it is, as opening it would.
async function finishSetup(url) {
  pairing = null
  const found = await admitted(String(url), false)
  if (found.error) return { error: found.error }
  await dropUnfitSignIn(found.url, found.identity, found.at)
  showServer(new URL('/setup/update', found.at).href)
  return { ok: true }
}

// A code typed on this device. The sign-in goes straight into the browser
// session as the server's own HttpOnly cookie, so no page script can read it.
async function redeem(url, code) {
  pairing = null
  if (!guards.validCode(code)) return { error: 'invalid' }
  const found = await admitted(url, false)
  if (found.error) return { error: found.error }
  let res, answer
  try {
    res = await postJson(found.at + API + '/pair/redeem', {
      code, device: `${os.hostname()} (WittyMediaClient)`.slice(0, 60), platform: OS_NAME,
    })
    answer = await guards.readJson(res)
  } catch (err) {
    log.noteError('warn', 'network', 'Signing in with a code failed', err, { where: found.url })
    return { error: guards.whyFailed(err) === 'certificate' ? 'certificate' : 'unreachable' }
  }
  const data = answer && typeof answer === 'object' ? answer : {}
  if (!res.ok || !guards.validToken(data.token)) {
    log.warn('network', `Signing in with a code was refused: ${res.status} ${guards.cleanMessage(data.reason)}`, { where: found.url })
    return { message: guards.cleanMessage(data.error), reason: guards.cleanMessage(data.reason) }
  }
  return keepSignIn(found, data.token)
}

// Enter a code: the code a server showed under Connect a device, typed here (code.js says how it is
// asked about without being given away). Every server this app can reach directly is asked: the ones
// found on the network, the ones remembered by an address, and the one chosen, if any. The first that
// proves it made the code signs this device in. Nothing about it is believed before the server has
// proved, with the identity key it signed for here, that it holds the code.
let codeTurn = 0
async function enterCode(typed, only) {
  pairing = null
  await finishForgetting()
  const clean = connectCode.cleanCode(typed)
  if (!clean) return { error: 'code-format' }
  const turn = ++codeTurn
  const j = startJoining('code at home', '')
  j.run.pass('read')
  const keys = connectCode.derive(clean)
  const urls = []
  const add = (u) => {
    const r = typeof u === 'string' && !p2p.isP2POrigin(u) ? normalizeAddress(u) : { error: 'skip' }
    if (!r.error && !urls.includes(r.url)) urls.push(r.url)
  }
  if (only) add(only)
  else {
    // Typed the moment the screen opened: what the network answers in the first ten seconds (two rounds of
    // asking, discover.js) counts too.
    for (let i = 0; i < 100 && !foundNow.length && stopDiscovery; i++) await new Promise((resolve) => setTimeout(resolve, 100))
    for (const f of foundNow) add(f.url)
    for (const s of saved.recent || []) add(s.url)
  }
  if (!urls.length) {
    log.info('network', `No server to ask about a code: discovery ${stopDiscovery ? 'running' : 'stopped'}, ${foundNow.length} found`)
    return { error: 'code-none' }
  }
  log.info('network', `Asking ${urls.length === 1 ? 'one server' : `${urls.length} servers`} about a code`)
  let refused = null
  let restarted = null
  let changed = false
  const tries = urls.map(async (url) => {
    // The server chosen on screen is held to the key the person was shown there, as a typed code
    // always was (admitted); any other is asked who it is now, and one that isn't who this app
    // remembers is skipped.
    let identity, at = url, name = ''
    if (url === only) {
      const found = await admitted(url, false)
      if (found.error === 'changed') changed = true
      if (found.error) return null
      identity = found.identity
      at = found.at
      name = found.name
    } else identity = await identify(url)
    if (!identity.publicKey || identity.state === 'bad' || identity.state === 'different') return null
    const post = async (path, body) => {
      const res = await postJson(at + API + path, body)
      return { status: res.status, data: await guards.readJson(res).catch(() => null) }
    }
    let answer
    try {
      answer = await connectCode.askServer({ post, identityKey: identity.publicKey, keys, device: deviceName(), platform: OS_NAME })
    } catch (err) {
      log.noteError('info', 'network', 'A server could not be asked about a code', err, { where: url })
      return null
    }
    if (answer.error === 'liar') log.warn('network', 'A server answered about a code without proving it made it, and was told nothing', { where: url })
    if (answer.error === 'refused' && (!refused || answer.proven)) refused = answer
    // Said only if no other server takes the code: one server's restart doesn't end another's code.
    if (answer.here === false && answer.restarted !== undefined) restarted = answer.restarted
    if (!answer.ok) return null
    if (!guards.validToken(answer.token)) return null
    return { url, at, identity, token: answer.token, name: name || guards.cleanName(answer.name) }
  })
  // The first to sign this device in; the rest are left to finish on their own.
  const won = await new Promise((resolve) => {
    let left = tries.length
    for (const t of tries) {
      t.then((r) => { if (r) resolve(r); else if (--left === 0) resolve(null) }, () => { if (--left === 0) resolve(null) })
    }
  })
  if (turn !== codeTurn) return { error: 'stopped' }
  if (won) {
    j.run.named(won.name)
    for (const step of connectSteps.ORDER) j.run.pass(step)
  }
  if (!won) {
    if (changed) return { error: 'changed' }
    if (refused) return { error: 'code-refused', message: guards.cleanMessage(refused.message), reason: guards.cleanMessage(refused.reason) }
    if (restarted !== null) return { error: 'code-used', message: guards.cleanMessage(restarted) }
    return { error: 'code-not-found' }
  }
  log.info('network', 'A code signed this device in', { where: won.url })
  return keepSignIn({ url: won.url, at: won.at, name: won.name, identity: won.identity }, won.token)
}

async function keepSignIn(found, token) {
  log.addSecret(token)
  try {
    await dropUnfitSignIn(found.url, found.identity, found.at)
    await setSignIn(new URL(found.at).origin, token, Date.now() / 1000 + SESSION_DAYS * 86400)
  } catch (err) {
    log.noteError('error', 'app', 'The sign-in could not be kept', err, { where: found.url })
    return { error: 'unreachable' }
  }
  await rememberServer(found.url, found.name, found.identity, shownLogo(found.url))
  showServer(found.at)
  return { ok: true }
}

const deviceName = () => `${os.hostname()} (WittyMediaClient)`.slice(0, 60)

// A code shown on this screen, which someone already signed in approves on a phone or a computer,
// with a QR code and a PIN that changes every 30 seconds: docs/CLIENT-API.md in the server's
// repository. The page gets the code and the address to show; the secret that collects the
// sign-in never leaves this process.
async function pairStart(url) {
  pairing = null
  const found = await admitted(url, false)
  if (found.error) return { error: found.error }
  let res, answer
  try {
    res = await postJson(found.at + API + '/auth/pair', { device: deviceName(), platform: OS_NAME })
    answer = await guards.readJson(res)
  } catch (err) {
    log.noteError('warn', 'network', 'Asking for a code to show failed', err, { where: found.url })
    return { error: guards.whyFailed(err) === 'certificate' ? 'certificate' : 'unreachable' }
  }
  const d = answer && typeof answer === 'object' ? answer : {}
  if (!res.ok || !guards.validPairSession(d.sessionId) || !guards.validDeviceSecret(d.deviceSecret) || !guards.validPin(d.pin) || !guards.validPairCode(d.code)) {
    log.warn('network', `Asking for a code to show was refused: ${res.status}`, { where: found.url })
    return { message: guards.cleanMessage(d.error) }
  }
  pairing = { url: found.url, at: found.at, secret: d.deviceSecret, session: d.sessionId }
  return {
    ok: true, code: d.code, intervalSec: guards.pollSeconds(d.intervalSec),
    pin: d.pin, pinSec: pinSeconds(d.pinExpiresAt, d.period),
    approveAt: guards.serverPage(found.url, d.approvePath, '/pair'),
    scan: guards.serverPage(found.url, d.approveUrl, `/pair?code=${encodeURIComponent(d.code)}`),
  }
}

// How long the PIN shown now lasts, in seconds, from when the server says it ends; this
// computer's clock may differ, so it is kept within one period.
function pinSeconds(expiresAt, period) {
  const p = Number.isFinite(period) && period > 0 && period <= 120 ? period : 30
  const left = Number.isFinite(expiresAt) ? Math.round(expiresAt - Date.now() / 1000) : p
  return Math.min(p, Math.max(1, left))
}

// The PIN to show now, for a secure pairing.
async function pairPin() {
  const asked = pairing
  if (!asked) return { error: 'expired' }
  try {
    const res = await fetchJson(`${asked.at}${API}/auth/pair/${encodeURIComponent(asked.session)}/pin`, { headers: { 'X-WMS-Pair-Secret': asked.secret } })
    const d = await guards.readJson(res)
    if (pairing !== asked) return { error: 'expired' }
    if (!res.ok || !d || !guards.validPin(d.pin)) return { error: res.status === 410 || res.status === 404 ? 'expired' : 'lost' }
    return { pin: d.pin, pinSec: pinSeconds(d.pinExpiresAt, d.period) }
  } catch (err) {
    log.noteError('info', 'network', 'Asking for the new PIN failed', err, { where: asked.url })
    return { error: 'lost' }
  }
}

// Has someone approved the code? Approved, the sign-in is kept as a typed code's is.
async function pairPoll() {
  const asked = pairing
  if (!asked) return { status: 'expired' }
  let res, answer
  try {
    res = await fetchJson(`${asked.at}${API}/auth/pair/${encodeURIComponent(asked.session)}`, { headers: { 'X-WMS-Pair-Secret': asked.secret } })
    answer = await guards.readJson(res)
  } catch (err) {
    log.noteError('info', 'network', 'Asking whether a code was approved failed', err, { where: asked.url })
    return { status: 'lost' }
  }
  // The screen moved on while this was asked: whatever the answer, it isn't wanted now.
  if (pairing !== asked) return { status: 'expired' }
  const data = answer && typeof answer === 'object' ? answer : {}
  if (data.status === 'pending' || data.status === 'slow-down') return { status: data.status, intervalSec: guards.pollSeconds(data.intervalSec, 0) }
  pairing = null
  if (data.status === 'denied') return { status: 'denied' }
  if (data.status !== 'approved' || !res.ok || !guards.validToken(data.token)) {
    if (data.status === 'approved') log.warn('network', 'A code was approved, but the sign-in that came with it was not one', { where: asked.url })
    return { status: 'expired' }
  }
  const found = await admitted(asked.url, false)
  if (found.error) return { error: found.error }
  return keepSignIn(found, data.token)
}

// Leaving a server leaves no valid sign-in behind, on this computer or on the server.
// The cookie goes first and at once, so nothing that happens next can reach it.
async function leaveServer() {
  const to = await reportTarget().catch(() => null)
  const origin = server
  await forgetP2P(to)
  saved.server = ''
  saveState()
  if (origin) await forgetSignIn(origin).catch((err) => log.noteError('warn', 'app', 'The sign-in could not be forgotten', err, { where: origin }))
  showConnect()
  if (!to) { closeTunnel(); return }
  try {
    const res = await fetchJson(to.origin + API + '/logout', { method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${to.token}` }, body: '{}' })
    res.body?.cancel().catch(() => {})
    if (!res.ok) log.info('network', `Ending the session was answered with ${res.status}`, { where: to.origin })
  } catch (err) {
    log.noteError('info', 'network', 'The session on the server could not be ended', err, { where: to.origin })
  }
  closeTunnel()
}

// ---------------------------------------------------------------- managing servers

// The list of remembered servers, opened from the menu while a server is in use. Nothing is
// left: the sign-in stays, and Back returns to the server. The one in use can be removed from
// here too (it is then signed out, after the time to undo); the list says which it is.
let managing = ''
function manageServers() {
  if (!saved.server) { if (!server) showConnect(); return }
  managing = saved.server
  showConnect({ manage: '1' })
}

// Back from the list to the server in use, if it is still remembered.
function backFromManaging() {
  const url = managing
  managing = ''
  if (url && saved.server === url) return startUp()
  return showConnect()
}

// What the list shows about the server in use while managing: its address, or '' for none.
const managedNow = () => (managing && saved.server === managing ? managing : '')

// ---------------------------------------------------------------- from away, on and off

// The server in use's entry, whichever way it is reached.
const entryInUse = () => (tunnel && server === tunnel.origin ? (saved.recent || []).find((s) => s.p2p && s.p2p.id === tunnel.id) : entryFor(server))

// awayState: whether the menu offers Stop or Connect again, or nothing (no helper, no server).
function awayState() {
  if (!server || !helperProgram()) return ''
  const entry = entryInUse()
  if (!entry) return ''
  return entry.awayOff ? 'off' : 'on'
}

// Stop: this computer is taken off the server's list of devices that may reach it from away
// and forgets how to; reached from away right now, that ends, back to the server list. As the
// Apple apps' You, From away.
async function stopAway() {
  const entry = entryInUse()
  if (!entry) return
  const away = !!tunnel && server === tunnel.origin
  const to = await reportTarget().catch(() => null)
  entry.awayOff = true
  saveState()
  await forgetP2P(to)
  log.info('p2p', 'Connecting from away was turned off for a server', { where: entry.url })
  updateMenu()
  if (away) { closeTunnel(); showConnect({ lost: '1' }) }
}

// Connect again: this computer goes back on the list now, if the server can be asked.
async function startAway() {
  const entry = entryInUse()
  if (!entry) return
  delete entry.awayOff
  saveState()
  updateMenu()
  await learnP2P()
}

// What the last run was using, if it still is who it was.
async function startUp() {
  await clearMergedAway()
  await finishForgetting() // removals the last run didn't get to finish
  const url = saved.server && (p2p.isP2POrigin(saved.server) || !normalizeAddress(saved.server).error) ? saved.server : ''
  if (!url) return showConnect()
  const entry = entryFor(url)
  let at = url
  let identity = p2p.isP2POrigin(url) ? { state: 'unreachable' } : await identify(url)
  if (identity.state === 'unreachable' && identity.why !== 'certificate' && entry && entry.p2p) {
    // Not at home: the other way, with something on screen to say so while it is found.
    showConnect({ away: '1' })
    awayGivenUp = false
    const via = await reachFromAway(entry)
    if (awayGivenUp) return undefined // they are choosing something else by now
    if (via.error) return showConnect({ 'away-failed': '1' })
    at = via.origin
    identity = await identify(via.entry.url, at)
    if (tunnel === null || tunnel.origin !== at) return undefined // given up on while it was asked
    if (identity.state !== 'same' && !(identity.state === 'none' && !via.entry.publicKey)) {
      closeTunnel()
      if (identity.state === 'unreachable') {
        const run = connectSteps.run('saved server', entry.p2p.id)
        ;['read', 'found', 'secure'].forEach(run.pass)
        checkFailed({}, run, connectSteps.of('slow-path', 'secure'))
      }
      return showConnect(identity.state === 'unreachable' ? { 'away-failed': '1' } : { mismatch: via.entry.url })
    }
    await dropUnfitSignIn(via.entry.url, identity, at)
    return openIfCompatible(at, via.entry.url)
  }
  if (identity.state === 'unreachable') return showConnect(identity.why === 'certificate' ? { certificate: '1' } : lostQuery(url))
  if (identity.state === 'different' || identity.state === 'bad') return showConnect({ mismatch: url })
  await dropUnfitSignIn(url, identity)
  if (identity.state !== 'none') {
    const known = (saved.recent || []).find((s) => s.url === url)
    await rememberServer(url, known ? known.name : 'WittyMediaServer', identity)
  }
  return openIfCompatible(at, url)
}

// The server the last run was using, once it is known to work with this app; if it doesn't (it was
// never updated to 0.9, or it wants a newer app) the server list says so instead.
async function openIfCompatible(at, url = at) {
  const away = viaTunnel(at + '/')
  const { fits, setupState } = await capabilitiesAt(at)
  // Reached from away and given up on while it was asked: they are choosing something else by now.
  if (away && (!tunnel || tunnel.origin !== at)) return undefined
  if (fits === 'ok' && setupState === 'post-update') return showConnect({ updated: url })
  if (fits === 'ok') return showServer(at)
  if (tunnel && tunnel.origin === at) closeTunnel()
  return showConnect(fits === 'server-old' || fits === 'app-old' || fits === 'certificate' ? { [fits]: '1' } : away ? { lost: '1' } : lostQuery(url))
}

function guardContent(wc) {
  wc.setWindowOpenHandler(({ url }) => { openOutside(url); return { action: 'deny' } })
  // The app's own loads don't come through will-navigate, so this is only ever a page asking.
  const stay = (redirect) => (e, url) => {
    const next = guards.navigation(url, { server, lastServer, redirect })
    if (next === 'allow') return
    e.preventDefault()
    if (next === 'outside') openOutside(url)
  }
  wc.on('will-navigate', stay(false))
  wc.on('will-redirect', stay(true))
  wc.on('will-attach-webview', (e) => e.preventDefault())
  // A server that can't be reached goes back to the connect screen and says so.
  wc.on('did-fail-load', (_e, code, desc, url, isMainFrame) => {
    if (!isMainFrame || code === -3) return
    log.warn('network', `A page failed to load: ${desc} (${code})`, { where: url })
    if (server) showConnect(guards.isCertificateCode(code) ? { certificate: '1' } : lostQuery(server))
  })
  wc.on('enter-html-full-screen', () => { htmlFullScreen = true; layout() })
  wc.on('leave-html-full-screen', () => { htmlFullScreen = false; layout() })
  wc.on('did-finish-load', () => {
    if (startedAfresh) wc.navigationHistory.clear()
    startedAfresh = false
    wc.focus()
  })
  keepPlaying(wc)
}

// What plays keeps playing when the window is hidden, minimised or covered (see playback.js). Kept
// awake, the page isn't throttled, so it never learns it's out of sight and pauses, and the system
// isn't allowed to suspend the app; the screen may still turn off.
let awakeBlocker = null
const awake = playback.create({
  apply(on) {
    if (!content || content.webContents.isDestroyed()) return
    content.webContents.setBackgroundThrottling(!on)
    if (on && awakeBlocker === null) awakeBlocker = powerSaveBlocker.start('prevent-app-suspension')
    if (!on && awakeBlocker !== null) {
      powerSaveBlocker.stop(awakeBlocker)
      awakeBlocker = null
    }
    log.info('app', on ? 'Something is playing: kept running in the background' : 'Nothing playing: the page may be slowed in the background')
  },
})

function keepPlaying(wc) {
  wc.on('media-started-playing', () => awake.playing(true))
  wc.on('media-paused', () => awake.playing(false))
  wc.on('audio-state-changed', (e) => awake.audible(e.audible))
  // A new page starts from nothing; moving around inside the server's own page doesn't.
  wc.on('did-start-navigation', (details) => { if (details.isMainFrame && !details.isSameDocument) awake.reset() })
  wc.on('render-process-gone', () => awake.reset())
}

// The app's own pages, from inside its package. No page needs anything from file://, so it
// has no special standing here, and a page on the app's own scheme can only reach these.
function servePages() {
  protocol.handle(guards.PAGE_SCHEME, async (request) => {
    const page = guards.pageFile(request.url)
    if (!page) return new Response('', { status: 404 })
    try {
      const body = await fs.promises.readFile(path.join(__dirname, page.folder, page.name))
      return new Response(body, {
        headers: { 'Content-Type': page.type, 'Content-Security-Policy': "frame-ancestors 'none'", 'X-Content-Type-Options': 'nosniff', 'Cache-Control': 'no-store' },
      })
    } catch {
      return new Response('', { status: 404 })
    }
  })
}

// The Mac's menu bar, which is where the title bar's Help is on a Mac.
function macMenu() {
  return Menu.buildFromTemplate(mac.menu({
    connected: Boolean(server), changeServer: () => leaveServer(), manageServers, away: awayState(), fromAway: showAwaySettings, zoom: zoomPage, openLogs, copyDiagnostics,
  }))
}

// The menu bar follows the server in use: Change server, and From away's Stop or Connect again.
function updateMenu() {
  if (MAC && Menu.getApplicationMenu()) Menu.setApplicationMenu(macMenu())
}

// In half steps, as Electron's own menu does. Nought is back to normal.
function zoomPage(step) {
  const wc = content.webContents
  wc.setZoomLevel(step ? wc.getZoomLevel() + step / 2 : 0)
}

// A double-click on the title bar does what the Mac is set to do. The system can answer it
// itself, so the app only does it if, a moment later, the window hasn't changed.
function titleDoubleClicked() {
  const action = mac.doubleClickAction(systemPreferences.getUserDefault('AppleActionOnDoubleClick', 'string'))
  if (action === 'none') return
  const look = () => ({ bounds: win.getBounds(), minimized: win.isMinimized() })
  const before = look()
  setTimeout(() => {
    if (win.isDestroyed() || mac.windowChanged(before, look())) return
    if (action === 'minimize') win.minimize()
    else if (win.isMaximized()) win.unmaximize()
    else win.maximize()
  }, mac.SETTLE_MS)
}

function createWindow() {
  const size = saved.window || {}
  // On a Mac the window keeps the system's buttons, over the left of the app's own title bar.
  const frame = MAC ? { titleBarStyle: 'hidden', trafficLightPosition: mac.windowButtonsAt(TITLE_BAR) } : { frame: false }
  win = new BaseWindow({
    width: size.width || 1280, height: size.height || 800, minWidth: 480, minHeight: 360, fullscreen: TV,
    ...frame, backgroundColor: '#0f1115', title: 'WittyMediaClient', show: true,
  })
  win.setMenu(null)

  secure = {
    contextIsolation: true, sandbox: true, nodeIntegration: false, nodeIntegrationInSubFrames: false, webSecurity: true, webviewTag: false,
    spellcheck: false, safeDialogs: true, devTools: !INSTALLED,
  }
  bar = new WebContentsView({ webPreferences: { ...secure, preload: path.join(__dirname, 'titlebar', 'preload.js') } })
  content = new WebContentsView({ webPreferences: { ...secure, preload: path.join(__dirname, 'preload.js'), autoplayPolicy: 'no-user-gesture-required', additionalArguments: TV ? ['--wittymedia-tv'] : [] } })
  // Before a page is ready, or while a server answers, a view is white unless told otherwise.
  bar.setBackgroundColor(BACKGROUND)
  content.setBackgroundColor(BACKGROUND)
  win.contentView.addChildView(bar)
  win.contentView.addChildView(content)
  guardContent(content.webContents)
  watchContents(content.webContents, 'page', () => showConnect(server ? { lost: '1' } : undefined))
  watchContents(bar.webContents, 'title bar', () => { quietly(bar.webContents.loadURL(BAR_PAGE)) })
  bar.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  bar.webContents.on('will-navigate', (e) => e.preventDefault())
  // The bar is a separate page, so Tab never reaches it from the one below. F6 does,
  // as it moves between panes in most programs. Nothing on a page can take it away.
  content.webContents.on('before-input-event', (e, input) => {
    if (!isF6(input) || !bar.getVisible()) return
    e.preventDefault()
    bar.webContents.focus()
    bar.webContents.send('focus-bar')
  })
  bar.webContents.on('before-input-event', (e, input) => {
    if (!isF6(input)) return
    e.preventDefault()
    content.webContents.focus()
  })

  layout()
  win.on('resize', () => {
    layout()
    // The size to come back to: not the whole screen, if that's what it is now.
    const { width, height } = win.getNormalBounds()
    saved.window = { width, height }
  })
  win.on('enter-full-screen', layout)
  win.on('leave-full-screen', layout)
  win.on('maximize', () => bar.webContents.send('maximized', true))
  win.on('unmaximize', () => bar.webContents.send('maximized', false))
  // The title fades with the system's buttons when another window is in front.
  if (MAC) {
    win.on('focus', () => bar.webContents.send('active', true))
    win.on('blur', () => bar.webContents.send('active', false))
  }
  win.on('closed', () => { endDiscovery(); saveState(); app.quit() })

  // A hidden view never finishes loading, and a TV hides the bar from the start: waiting for it left a TV's window
  // blank. A TV starts at once; the bar loads whenever it's shown, and has nothing to say on a TV until then.
  const barLoaded = bar.webContents.loadURL(BAR_PAGE)
  ;(TV ? Promise.resolve() : barLoaded).then(startUp).catch((err) => {
    log.noteError('error', 'crash', 'The window could not be got ready', err, { page: 'main process' })
    showConnect()
  })
  if (TV) barLoaded.catch((err) => log.noteError('warn', 'app', 'The title bar could not be loaded', err, { page: 'main process' }))
}

ipcMain.handle('probe', (e, url) => (fromConnect(e) ? probe(String(url)) : { error: 'invalid' }))
ipcMain.handle('recent', (e) => (fromConnect(e) ? recentForPage() : []))
ipcMain.handle('forget', (e, urls) => (fromConnect(e) ? forgetServers(urls) : { ok: false }))
ipcMain.handle('forget-undo', (e) => (fromConnect(e) ? undoForget() : { ok: false }))
// Opened from the menu while a server is in use: which one, and the way back to it.
ipcMain.handle('managing', (e) => (fromConnect(e) ? { url: managedNow() } : { url: '' }))
ipcMain.on('manage-back', (e) => { if (fromConnect(e)) backFromManaging() })
// The undo on screen has gone, or the person said yes to a question that had no undo.
ipcMain.handle('forget-finish', async (e) => { if (fromConnect(e)) await finishForgetting(); return { ok: true } })
// Right-click on a remembered server. The page does the removing, as it does for its own button.
ipcMain.on('server-menu', (e, url, at) => {
  if (!fromConnect(e) || !entryFor(String(url))) return
  const page = e.sender
  const { width, height } = win.getContentBounds()
  const point = guards.menuPoint(at, width, height)
  Menu.buildFromTemplate([
    { label: 'Remove this server', click: () => { if (!page.isDestroyed()) page.send('forget-ask', String(url)) } },
  ]).popup({ window: win, ...(point.x === undefined ? {} : { x: point.x, y: point.y + (bar.getVisible() ? TITLE_BAR : 0) }) })
})
ipcMain.handle('redeem', (e, url, code) => (fromConnect(e) ? redeem(String(url), String(code)) : { error: 'invalid' }))
ipcMain.handle('enter-code', (e, code, only) => (fromConnect(e) ? enterCode(String(code).slice(0, 40), only ? String(only).slice(0, 2048) : '') : { error: 'invalid' }))
ipcMain.on('enter-code-stop', (e) => { if (fromConnect(e)) codeTurn++ })
ipcMain.handle('open-server', (e, request) => (fromConnect(e) ? openServer(request) : { error: 'invalid' }))
ipcMain.handle('finish-setup', (e, url) => (fromConnect(e) ? finishSetup(String(url)) : { error: 'invalid' }))
ipcMain.handle('pair-start', (e, url) => (fromConnect(e) ? pairStart(String(url)) : { error: 'invalid' }))
ipcMain.handle('pair-poll', (e) => (fromConnect(e) ? pairPoll() : { status: 'expired' }))
ipcMain.handle('pair-pin', (e) => (fromConnect(e) ? pairPin() : { error: 'expired' }))
ipcMain.on('pair-stop', (e) => { if (fromConnect(e)) pairing = null })
ipcMain.handle('p2p-invite', (e, link) => (fromConnect(e) ? joinByInvite(String(link).slice(0, 4096)) : { error: 'invite' }))
// The connecting screen: how the join going on now is getting on, and Cancel.
ipcMain.handle('join-progress', (e) => (fromConnect(e) ? joinProgress() : null))
ipcMain.on('join-cancel', (e) => { if (fromConnect(e)) cancelJoining() })
// The connection check (connect.js, checkScreen): the last failed connection from away, its details copied, or saved
// to a file to send. The details were cleaned of keys and tokens when the check was made.
ipcMain.handle('connect-check', (e) => (fromConnect(e) ? lastCheck : null))
ipcMain.handle('connect-check-copy', (e) => {
  if (!fromConnect(e) || !lastCheck) return false
  clipboard.writeText(lastCheck.details)
  return true
})
ipcMain.handle('connect-check-save', async (e) => {
  if (!fromConnect(e) || !lastCheck) return false
  const win = BaseWindow.getFocusedWindow() || undefined
  const at = await dialog.showSaveDialog(win, { defaultPath: path.join(app.getPath('documents'), 'WittyMediaClient connection check.txt'), filters: [{ name: 'Text', extensions: ['txt'] }] })
  if (at.canceled || !at.filePath) return false
  await fs.promises.writeFile(at.filePath, `${lastCheck.details}\n`)
  return true
})
ipcMain.handle('away-info', (e) => (fromConnect(e) ? awayInfo() : { available: false, server: false }))
ipcMain.on('away-choice', (e, stop) => { if (fromConnect(e)) awayChoice(stop === true) })
// Giving up on a server being reached from away: whatever comes of it isn't wanted now.
ipcMain.on('p2p-stop', (e) => { if (fromConnect(e)) { awayGivenUp = true; closeTunnel() } })

ipcMain.on('discover-start', (e) => {
  if (!fromConnect(e)) return
  endDiscovery()
  const page = e.sender
  stopDiscovery = startDiscovery((servers) => {
    foundNow = servers
    if (!page.isDestroyed()) page.send('servers', servers)
  })
})

ipcMain.on('open-logs', (e) => { if (fromConnect(e)) openLogs() })
// The server's Settings, in this app, has this app's own rows as the phone apps do (the server's settingsmenu.json):
// its servers, From away and its log. Only the server's own page asks, and only for these.
ipcMain.handle('settings-info', (e) => {
  if (!fromServerPage(e)) return null
  const away = awayState()
  return { servers: (saved.recent || []).length, away: away !== '', awayWords: away === 'on' ? 'On' : away === 'off' ? 'Off' : '' }
})
ipcMain.on('settings-open', (e, id) => {
  if (!fromServerPage(e)) return
  if (id === 'servers') manageServers()
  else if (id === 'away' && awayState()) showAwaySettings()
  else if (id === 'appLog') openLogs()
})

// The website's "Keep playing when this tab is in the background": false only when it's turned off.
ipcMain.on('background-play', (e, on) => { if (fromServerPage(e)) awake.allowed(on !== false) })

// Theme colours from the server's page: checked strictly, since a page decides them.
ipcMain.on('theme', (e, t) => {
  if (!fromServerPage(e) || !t) return
  const ok = (c) => typeof c === 'string' && COLOUR.test(c)
  // A hairline in a form this check doesn't know mustn't stop the rest applying.
  if (!ok(t.bg) || !ok(t.fg)) return
  const theme = { bg: t.bg, fg: t.fg, border: ok(t.border) ? t.border : 'transparent' }
  bar.webContents.send('theme', theme)
  if (tvMenu) tvMenu.webContents.send('theme', theme)
})

// A game on someone's own PC, handed to the Moonlight app. The page gets a yes or a no.
ipcMain.handle('moonlight-status', (e) => (fromServerPage(e) ? moonlight.status() : { installed: false }))
ipcMain.handle('moonlight-launch', (e, args) => (fromServerPage(e) ? launchMoonlight(args) : { ok: false, error: moonlight.REFUSED }))

ipcMain.on('window', (e, action, at) => {
  if (!fromBar(e)) return
  if (action === 'minimize') win.minimize()
  else if (action === 'maximize') { if (win.isMaximized()) win.unmaximize(); else win.maximize() }
  else if (action === 'close') win.close()
  else if (action === 'change-server') leaveServer()
  else if (action === 'help') showHelpMenu(at)
  else if (action === 'double-click' && MAC) titleDoubleClicked()
  else if (action === 'focus-page') content.webContents.focus()
})

// Back on a TV: Escape that the page didn't use goes back, and with nowhere to go it's the menu.
ipcMain.on('tv-back', (e, stepBack) => {
  if (!TV || !(fromConnect(e) || fromServerPage(e))) return
  const { navigationHistory } = content.webContents
  if (!navigationHistory.canGoBack()) openTvMenu()
  else if (stepBack === true) navigationHistory.goBack()
})

ipcMain.on('tv-menu', (e, action) => {
  if (!TV || !tvMenu || e.sender !== tvMenu.webContents) return
  if (action === 'close') closeTvMenu()
  else if (action === 'change-server') { closeTvMenu(); leaveServer() }
  else if (action === 'manage-servers') { closeTvMenu(); manageServers() }
  else if (action === 'away') { closeTvMenu(); if (awayState() === 'on') stopAway(); else if (awayState() === 'off') startAway() }
  else if (action === 'quit') win.close()
})

// Every page gets the sandbox, whatever made it. The default menu's shortcuts aren't for this app,
// and a Mac gets its own once the app is ready.
app.enableSandbox()
if (TV && process.platform !== 'win32' && process.platform !== 'darwin') for (const [name, value] of tv.switches(process.env)) app.commandLine.appendSwitch(name, value)
Menu.setApplicationMenu(null)
protocol.registerSchemesAsPrivileged([{ scheme: guards.PAGE_SCHEME, privileges: { standard: true, secure: true } }])

// One window only: a second launch brings the first to the front.
if (!app.requestSingleInstanceLock()) app.quit()
else {
  app.on('second-instance', () => {
    if (!win || win.isDestroyed()) return
    if (win.isMinimized()) win.restore()
    win.focus()
  })
  log.info('app', `Started, version ${app.getVersion()}, ${DEVICE}`)
  // Listening doesn't change the answer: without preventDefault a bad certificate stays refused.
  app.on('certificate-error', (_e, _wc, url, error, _cert, _done, isMainFrame) => {
    log.warn('network', `A certificate was refused: ${error}${isMainFrame ? ', for the page itself' : ''}`, { where: url })
  })
  // Left alone, Electron answers a request for a client certificate with the first one it
  // finds, which tells a server who someone is. Nothing here uses them, so it gets none.
  app.on('select-client-certificate', (e, _wc, url, _list, done) => {
    e.preventDefault()
    log.warn('network', 'A server asked for a client certificate and got none', { where: url })
    done(null)
  })
  app.on('child-process-gone', (_e, details) => {
    if (details.reason === 'clean-exit') return
    log.error('crash', `A ${details.type} process stopped: ${details.reason}, exit code ${details.exitCode}${details.name ? `, ${details.name}` : ''}`, { page: 'main process' })
  })
  app.whenReady().then(() => {
    saved = state.load(stateFile())
    servePages()
    // The spell checker can fetch dictionaries from a third party. Nothing here uses it. Turning
    // it off isn't enough to stop that: it still fetches for the languages it has.
    session.defaultSession.setSpellCheckerEnabled(false)
    if (process.platform !== 'darwin') session.defaultSession.setSpellCheckerLanguages([])
    // Pages may go fullscreen and copy text, and the server's own may lock the mouse for a
    // game. Camera, location and the rest stay off. WebRTC to receive a stream and the
    // Gamepad API don't ask for anything.
    const allowed = (perm, url) => moonlight.permissionAllowed(perm, url, server)
    session.defaultSession.setPermissionRequestHandler((_wc, perm, done, details) => done(allowed(perm, details.requestingUrl)))
    session.defaultSession.setPermissionCheckHandler((_wc, perm, origin) => allowed(perm, origin))
    // Someone signed in through the server's page: reports waiting can go now.
    session.defaultSession.cookies.on('changed', (_e, cookie, _cause, removed) => {
      if (removed || cookie.name !== SESSION_COOKIE) return
      log.kick()
      signIn.changed(cookie, removed, server)
    })
    // A server's page can save what the server sends. Nothing else can ask for a save.
    const maySave = guards.budget()
    session.defaultSession.on('will-download', (e, item) => {
      if (guards.downloadAllowed(item.getURL(), server) && maySave()) return
      e.preventDefault()
      log.warn('network', 'A download was refused', { where: item.getURL().slice(0, 200) })
    })
    createWindow()
    // Waking up is often waking up somewhere else: a connection from away is looked at again.
    powerMonitor.on('resume', () => { if (tunnel) tunnel.run.networkChanged() })
    if (MAC) Menu.setApplicationMenu(macMenu())
  }).catch((err) => {
    // There's no window and never will be, and an app with none can't be closed.
    log.noteError('error', 'crash', 'The app could not start', err, { page: 'main process' })
    log.drainSync()
    app.exit(1)
  })
  app.on('window-all-closed', () => app.quit())
  app.on('before-quit', () => { closeTunnel(); log.flush() }) // one last try, which may not finish
  app.on('will-quit', () => log.drainSync())
}
