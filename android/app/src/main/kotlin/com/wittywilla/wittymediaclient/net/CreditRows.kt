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

    /** A Credits section with more people than this has a box to find someone in it. */
    const val FIND_FROM = 24

    /**
     * Which parts share a line, the same rule on every client: parts in order; a part joins the line it follows when its
     * cards fit beside what is already there, [separator] between them; otherwise it starts the next line. A part wider
     * than the line is a line of its own and scrolls sideways. [parts] are (id, cards, Show all included); [width] the
     * room for a line, [card] a card's width and [gap] the space between cards. No width yet: a line for each part.
     */
    fun lines(parts: List<Pair<String, Int>>, width: Float, card: Float, gap: Float, separator: Float): List<List<String>> {
        val lines = mutableListOf<MutableList<String>>()
        var used = 0f
        for ((id, cards) in parts) {
            if (cards <= 0) continue
            val own = minOf(width, cards * card + (cards - 1) * gap)
            if (lines.isNotEmpty() && used > 0f && width > 0f && used + separator + own <= width) {
                lines.last().add(id)
                used += separator + own
            } else {
                lines.add(mutableListOf(id))
                used = own
            }
        }
        return lines
    }

    private val marks = Regex("\\p{M}+")
    private val spaces = Regex("\\s+")
    private fun fold(s: String) = java.text.Normalizer.normalize(s, java.text.Normalizer.Form.NFKD).replace(marks, "").lowercase()

    /** Whether a person is found by the find box: their name or part or job holds every word typed, any case, accents ignored. */
    fun matches(name: String, part: String, query: String): Boolean {
        val words = fold(query).split(spaces).filter { it.isNotEmpty() }
        if (words.isEmpty()) return true
        val hay = fold("$name $part")
        return words.all { it in hay }
    }
}
