// The connect page of a plain web browser: see index.html.
(function () {
  const KEPT = 'wmc.servers'
  const WAIT = 8000
  const rules = self.WittyAddress
  const at = (id) => document.getElementById(id)
  const [form, field, said, button, list] = ['form', 'address', 'said', 'connect', 'servers'].map(at)
  const WHY = {
    empty: "Enter your server's address.",
    invalid: "That doesn't look like an address.",
    scheme: 'An address starts with http:// or https://.',
    credentials: "Leave the name and password out of the address. The server asks for them itself.",
    'public-http': 'An address on the internet has to start with https://.',
    'not-server': "Something answered there, but it isn't a WittyMediaServer.",
    unreachable: "Nothing answered there. Check the address, and that this device is on the server's network.",
    blocked: "This page was opened over https, so the browser won't let it reach a server without it. Open the server's address in the browser itself.",
  }

  function kept() {
    try { return rules.cleanRecent(JSON.parse(localStorage.getItem(KEPT) || '[]')) } catch (e) { return [] }
  }
  function keep(servers) {
    try { localStorage.setItem(KEPT, JSON.stringify(rules.cleanRecent(servers))) } catch (e) { /* a private window keeps nothing */ }
  }

  // Asks an address who it is. Nothing is sent with it: no sign-in, no cookies.
  async function probe(text) {
    const { url, error } = rules.normalizeAddress(text)
    if (error) return { error }
    if (location.protocol === 'https:' && url.startsWith('http:')) return { error: 'blocked' }
    const stop = new AbortController()
    const late = setTimeout(() => stop.abort(), WAIT)
    try {
      const answer = await fetch(url + '/api/v2/server', { credentials: 'omit', referrerPolicy: 'no-referrer', signal: stop.signal })
      const server = await answer.json()
      if (!server || server.product !== 'WittyMediaServer') return { error: 'not-server' }
      return { url, name: typeof server.name === 'string' ? server.name : '' }
    } catch (e) {
      return { error: e instanceof SyntaxError ? 'not-server' : 'unreachable' }
    } finally { clearTimeout(late) }
  }

  async function connect(text) {
    if (button.disabled) return
    said.textContent = ''
    button.disabled = true
    button.textContent = 'Connecting…'
    const found = await probe(text)
    button.disabled = false
    button.textContent = 'Connect'
    if (found.error) {
      said.textContent = WHY[found.error]
      field.value = text
      field.focus()
      return
    }
    keep([found, ...kept().filter((server) => server.url !== found.url)])
    location.href = found.url
  }

  function show() {
    const servers = kept()
    at('known').hidden = servers.length === 0
    list.textContent = ''
    for (const server of servers) {
      const line = document.createElement('li')
      const go = document.createElement('button')
      go.className = 'go'
      go.textContent = server.name || server.url
      const where = document.createElement('small')
      where.textContent = server.url
      go.appendChild(where)
      go.addEventListener('click', () => connect(server.url))
      const forget = document.createElement('button')
      forget.textContent = 'Remove'
      forget.setAttribute('aria-label', 'Remove ' + (server.name || server.url))
      forget.addEventListener('click', () => {
        keep(kept().filter((one) => one.url !== server.url))
        show();
        (list.querySelector('button') || field).focus()
      })
      line.append(go, forget)
      list.appendChild(line)
    }
  }

  // A remote has four arrows and no Tab key.
  document.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key]
    const sideways = event.key === 'ArrowLeft' || event.key === 'ArrowRight'
    if (!step || (sideways && document.activeElement === field)) return
    const stops = Array.from(document.querySelectorAll('button, input')).filter((one) => one.offsetParent)
    const next = stops[stops.indexOf(document.activeElement) + step]
    if (next) { next.focus(); event.preventDefault() }
  })
  form.addEventListener('submit', (event) => { event.preventDefault(); connect(field.value) })
  // Back from the server's site, the browser may show this page as it was left.
  self.addEventListener('pageshow', show)
  show();
  (list.querySelector('button') || field).focus()
})()
