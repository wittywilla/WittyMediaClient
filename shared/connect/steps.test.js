// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
const test = require('node:test')
const assert = require('node:assert/strict')
const file = require('../data/connect-steps.json')
const { create } = require('./steps.js')

const steps = create(file)

test('every case in the shared file is answered as the server answers it', () => {
  assert.ok(file.cases.length >= 10)
  for (const c of file.cases) {
    const f = steps.classify(c.reason, c.text, c.step)
    assert.equal(f.code, c.code, JSON.stringify(c))
    assert.equal(f.step, c.at, JSON.stringify(c))
    assert.ok(f.say && f.next)
  }
  assert.deepEqual(steps.steps.map((s) => s.id), ['read', 'found', 'secure', 'signin'])
})

test('a run ticks the steps up to the one that failed, and none after it', () => {
  const r = steps.run('invite', '12D3KooWAbCdEfGhIjKlMnOpQrStUvWxYz')
  r.pass('read'); r.pass('found')
  r.fail(steps.classify('', "the server was found, but a direct connection through both routers couldn't be made", 'secure'))
  assert.deepEqual(r.states().map((s) => s.state), ['ok', 'ok', 'fail', 'skip'])

  const late = steps.run('invite')
  ;['read', 'found', 'secure'].forEach(late.pass)
  assert.equal(late.fail(steps.classify('', "the server didn't answer in time", 'signin')).step, 'signin')
  const slow = steps.run('invite')
  ;['read', 'found', 'secure'].forEach(slow.pass)
  assert.equal(slow.fail(steps.of('slow-path', 'secure')).step, 'secure')
})

test('while connecting, the step being tried is "now", with its words, and the slow hint comes after a while', () => {
  const r = steps.run('invite', 'server')
  let p = r.progress()
  assert.deepEqual(p.steps.map((s) => s.state), ['now', 'wait', 'wait', 'wait'])
  assert.equal(p.step, 'read')
  r.pass('read')
  r.pass('found')
  r.named('Living room')
  p = r.progress()
  assert.deepEqual(p.steps.map((s) => s.state), ['ok', 'ok', 'now', 'wait'])
  assert.equal(p.doing, 'Looking for a way to reach your server…')
  assert.equal(p.name, 'Living room')
  assert.equal(p.slow, '')
  p = r.progress(Date.now() + 11000)
  assert.equal(p.slow, file.slow.say)
  assert.equal(p.clock, '0:11')
  r.fail(steps.of('slow-path', 'secure'))
  p = r.progress(Date.now() + 11000)
  assert.deepEqual(p.steps.map((s) => s.state), ['ok', 'ok', 'fail', 'skip'])
  assert.equal(p.doing, '')
  assert.equal(p.slow, '')
})

test('every step says what it is doing while it is tried', () => {
  for (const s of file.steps) assert.match(s.doing, /…$/, s.id)
  assert.ok(file.slow.after > 0 && file.slow.say.endsWith('.'))
})
