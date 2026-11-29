// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Works with arrows, OK and Back alone, or a controller. Up and down go round the list, and Back closes it.
(function () {
  const close = () => window.wittyBar.menu('close')

  document.getElementById('stay').addEventListener('click', close)
  document.getElementById('change').addEventListener('click', () => window.wittyBar.menu('change-server'))
  document.getElementById('manage').addEventListener('click', () => window.wittyBar.menu('manage-servers'))
  document.getElementById('away').addEventListener('click', () => window.wittyBar.menu('away'))
  document.getElementById('quit').addEventListener('click', () => window.wittyBar.menu('quit'))

  function move(step) {
    const list = Array.from(document.querySelectorAll('button')).filter((b) => !b.hidden)
    const here = list.indexOf(document.activeElement)
    list[(here + step + list.length) % list.length].focus()
  }

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' || e.key === 'BrowserBack' || e.key === 'GoBack') {
      e.preventDefault()
      close()
      return
    }
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
    e.preventDefault()
    move(e.key === 'ArrowDown' ? 1 : -1)
  })

  // A controller: the server's page reads it for itself, and the app holds that back while this menu is open,
  // so the menu reads it here. Up and down (the D-pad or the left stick), A presses, B closes. Read only while
  // the menu is shown. A button already down when it opens (the B that opened it) counts once it is let go.
  const PAD_EVERY_MS = 16
  const FIRST_REPEAT_MS = 420
  const REPEAT_MS = 110
  let padTimer = 0
  let open = false
  let ignored = new Set()
  const held = new Map() // what is down -> when it next repeats
  function padNow() {
    const down = new Set()
    for (const pad of navigator.getGamepads ? navigator.getGamepads() : []) {
      if (!pad) continue
      const pressed = (i) => !!(pad.buttons[i] && pad.buttons[i].pressed)
      const y = pad.axes[1] || 0
      if (pressed(12) || y < -0.5) down.add('up')
      if (pressed(13) || y > 0.5) down.add('down')
      if (pressed(0)) down.add('ok')
      if (pressed(1)) down.add('back')
    }
    return down
  }
  function padAct(what) {
    if (what === 'up') move(-1)
    else if (what === 'down') move(1)
    else if (what === 'ok' && document.activeElement && document.activeElement.tagName === 'BUTTON') document.activeElement.click()
    else if (what === 'back') close()
  }
  function padRead() {
    if (document.hidden) { stopPad(); return } // and again when it is seen
    const down = padNow()
    const now = performance.now()
    for (const what of ignored) if (!down.has(what)) ignored.delete(what)
    for (const what of held.keys()) if (!down.has(what)) held.delete(what)
    for (const what of down) {
      if (ignored.has(what) || held.has(what) && (what === 'ok' || what === 'back')) continue
      const next = held.get(what)
      if (next === undefined) {
        held.set(what, now + FIRST_REPEAT_MS)
        padAct(what)
      } else if (now >= next) {
        held.set(what, now + REPEAT_MS)
        padAct(what)
      }
    }
  }
  function startPad() {
    ignored = padNow()
    held.clear()
    if (!padTimer) padTimer = setInterval(padRead, PAD_EVERY_MS)
  }
  function stopPad() {
    clearInterval(padTimer)
    padTimer = 0
    held.clear()
  }
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stopPad()
    else if (open) startPad()
  })
  window.wittyBar.onMenuClosed(() => { open = false; stopPad() })

  window.wittyBar.onMenu(({ hasServer, away }) => {
    open = true
    startPad()
    const awayButton = document.getElementById('away')
    awayButton.hidden = !away
    awayButton.textContent = away === 'off' ? 'Connect away from home again' : 'Stop connecting away from home'
    document.getElementById('change').hidden = !hasServer
    document.getElementById('manage').hidden = !hasServer
    document.getElementById('stay').focus()
  })
  window.wittyBar.onTheme((t) => {
    const root = document.documentElement.style
    root.setProperty('--bg', t.bg)
    root.setProperty('--fg', t.fg)
    if (t.border !== 'transparent') root.setProperty('--border', t.border)
  })
})()
