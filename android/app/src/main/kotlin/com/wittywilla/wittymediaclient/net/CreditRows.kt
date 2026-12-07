// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

// The rows a Credits section is drawn as (the server's docs/SDUI.md, Cast and crew), the same on every client: one row
// of person cards for each part that has people (the cast, the guest stars, then each crew department), in the order
// the section's groups give, a part no group names after them. Every row has a heading but a cast with nothing else
// under "Cast and crew"; the first row ends with Show all when the server has more.
object CreditRows {
    data class Row(val id: String, val label: String, val heading: Boolean, val showAll: Boolean)

    /** [groups] are the section's props.groups as (id, label); [cards] each person card's group, in order. */
    fun plan(groups: List<Pair<String, String>>, cards: List<String>, hasMore: Boolean): List<Row> {
        val having = cards.toSet()
        val order = (groups.map { it.first } + cards).distinct().filter { it in having }
        return order.mapIndexed { i, id ->
            val label = groups.firstOrNull { it.first == id }?.second.orEmpty().ifEmpty { id.replaceFirstChar { it.uppercase() } }
            Row(id, label, heading = id != "cast" || order.size > 1, showAll = hasMore && i == 0)
        }
    }
}
