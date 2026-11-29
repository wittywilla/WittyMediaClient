// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
const test = require('node:test')
const assert = require('node:assert')
const { signIns } = require('../signins.js')

// A cookie jar as Chromium keeps one: by the machine's name, whatever the port.
function hostJar() {
  const cookies = new Map() // hostname -> cookie
  const host = (url) => new URL(url).hostname
  return {
    cookies,
    sent: (url) => (cookies.get(host(url)) || {}).value,
    get: async ({ url, name }) => { const c = cookies.get(host(url)); return c && c.name === name ? [c] : [] },
    set: async (c) => { cookies.set(host(c.url), { ...c, domain: host(c.url) }) },
    remove: async (url, name) => { const c = cookies.get(host(url)); if (c && c.name === name) cookies.delete(host(url)) },
  }
}

function setUp() {
  const jar = hostJar()
  let owners = {}
  const s = signIns({ jar, name: 'wms_token', owners: () => owners, setOwners: (o) => { owners = o } })
  return { jar, s, owners: () => owners }
}

const A = 'http://127.0.0.1:8096'
const B = 'http://127.0.0.1:8097'

test('two servers on one machine: neither ever gets the other\'s sign-in', async () => {
  const { jar, s, owners } = setUp()
  await s.takeTurn(A)
  await s.set(A, 'token-for-a', 1e10)
  assert.deepStrictEqual(owners(), { '127.0.0.1': A })

  // B is opened: A's sign-in goes aside, and nothing is sent to B.
  await s.takeTurn(B)
  assert.strictEqual(jar.sent(B), undefined)
  assert.ok(s.asideFor(A))
  await s.set(B, 'token-for-b', 1e10)
  assert.deepStrictEqual(owners(), { '127.0.0.1': B })

  // Back to A: A has its own again, and B's waits.
  await s.takeTurn(A)
  assert.strictEqual(jar.sent(A), 'token-for-a')
  assert.ok(s.asideFor(B))
  assert.deepStrictEqual(owners(), { '127.0.0.1': A })

  // And to B once more.
  await s.takeTurn(B)
  assert.strictEqual(jar.sent(B), 'token-for-b')
})

test('a server on another machine, or the same one again, changes nothing', async () => {
  const { jar, s, owners } = setUp()
  await s.set(A, 'token-for-a', 1e10)
  await s.takeTurn(A)
  await s.takeTurn('http://192.168.1.20:8096')
  assert.strictEqual(jar.sent(A), 'token-for-a')
  assert.deepStrictEqual(owners(), { '127.0.0.1': A })
})

test('a sign-in forgotten is not kept aside, and the cookie is nobody\'s', async () => {
  const { jar, s, owners } = setUp()
  await s.set(A, 'token-for-a', 1e10)
  await s.takeTurn(B)
  s.forget(A)
  assert.ok(!s.asideFor(A))
  await s.takeTurn(A)
  assert.strictEqual(jar.sent(A), undefined)
  assert.deepStrictEqual(owners(), {})
})

test('a sign-in a page made is its server\'s; one the app made is not claimed twice', async () => {
  const { s, owners } = setUp()
  s.changed({ name: 'wms_token', value: 'from-the-form', domain: '127.0.0.1' }, false, B)
  assert.deepStrictEqual(owners(), { '127.0.0.1': B })
  await s.set(A, 'set-by-app', 1e10)
  s.changed({ name: 'wms_token', value: 'set-by-app', domain: '127.0.0.1' }, false, B)
  assert.deepStrictEqual(owners(), { '127.0.0.1': A }, 'the open page is not the one that set it')
  s.changed({ name: 'other', value: 'x', domain: '127.0.0.1' }, false, B)
  s.changed({ name: 'wms_token', value: 'elsewhere', domain: 'nas.local' }, false, B)
  assert.deepStrictEqual(owners(), { '127.0.0.1': A })
})
