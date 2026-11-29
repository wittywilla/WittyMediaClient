// SPDX-License-Identifier: GPL-3.0-or-later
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

// A server's sign-in is its own cookie, and cookies are kept by a machine's name, not its port: two
// servers on one machine share one. `owners` (kept in the state file) says whose the cookie on each
// machine is now. The other server's is set aside here, in memory and never on disk, while it isn't
// in use, and only ever goes back to the address it came from.
//   jar: Electron's session.cookies, or anything with its get, set and remove
//   owners(): the { hostname: origin } list; setOwners(list) keeps a new one
function signIns({ jar, name, owners, setOwners }) {
  const setAside = new Map() // origin -> its cookie
  const setHere = new Map() // a sign-in this app just set -> where it was set
  const hostOf = (origin) => new URL(origin).hostname

  function own(origin) {
    const host = hostOf(origin)
    if (owners()[host] === origin) return
    setOwners({ ...owners(), [host]: origin })
  }

  function disown(host) {
    const next = { ...owners() }
    delete next[host]
    setOwners(next)
  }

  async function set(origin, value, expirationDate) {
    setHere.set(value, origin)
    await jar.set({ url: origin, name, value, httpOnly: true, sameSite: 'lax', secure: origin.startsWith('https:'), expirationDate })
    own(origin)
  }

  // Before anything goes to the server at `origin`: the cookie on its machine is made its own, or
  // there is none. Another server's goes aside, and this one's, if it was aside, comes back.
  async function takeTurn(origin) {
    const host = hostOf(origin)
    const owner = owners()[host]
    if (!owner || owner === origin) return
    const [theirs] = await jar.get({ url: owner, name })
    if (theirs) setAside.set(owner, theirs)
    await jar.remove(owner, name)
    const mine = setAside.get(origin)
    setAside.delete(origin)
    disown(host)
    if (mine) await set(origin, mine.value, mine.expirationDate)
  }

  // A sign-in forgotten for good: nothing of it is kept aside, and the machine's cookie is nobody's.
  function forget(origin) {
    setAside.delete(origin)
    const host = hostOf(origin)
    if (owners()[host] === origin) disown(host)
  }

  // The cookie changed: one this app set is already noted; one a page set (a server's own sign-in
  // form) belongs to the server that page is from, if it is on that machine.
  function changed(cookie, removed, showing) {
    if (removed || cookie.name !== name) return
    if (setHere.has(cookie.value)) { setHere.delete(cookie.value); return }
    try {
      if (showing && hostOf(showing) === String(cookie.domain || '').replace(/^\./, '')) own(new URL(showing).origin)
    } catch { /* not an address */ }
  }

  return { set, takeTurn, forget, changed, asideFor: (origin) => setAside.has(origin) }
}

module.exports = { signIns }
