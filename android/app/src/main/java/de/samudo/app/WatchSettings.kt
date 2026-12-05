// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package de.samudo.app

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import de.samudo.app.mobile.WatchChoice
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The height of one view on the page, the step a drag moves by. */
private val ROW = 52.dp

/**
 * „Uhren“ (ADR 0154 §8, §10): which views a watch shows, in which order,
 * and which adapter apps may ask for them. The views are chosen once for
 * all watches; the chosen ones stand first and are dragged by the handle.
 * An adapter appears here when it has called the app, with its name and
 * the fingerprint of its signature, to allow or dismiss. Both are kept on
 * this phone, each change at once.
 */
@Composable
fun WatchSection(tick: Int, changed: () -> Unit, back: () -> Unit) {
    val context = LocalContext.current
    val t = LocalTokens.current
    var views by remember { mutableStateOf<List<WatchChoice>>(emptyList()) }
    var adapters by remember { mutableStateOf<List<Pair<Adapter, String>>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    // Bumped when the list of adapters was changed here.
    var listed by remember { mutableIntStateOf(0) }
    var dragging by remember { mutableStateOf<String?>(null) }
    var offset by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(tick) {
        if (dragging != null) return@LaunchedEffect
        views = withContext(Dispatchers.IO) { runCatching { Store.get(context).watchViews() }.getOrDefault(emptyList()) }
    }
    LaunchedEffect(tick, listed) {
        adapters = withContext(Dispatchers.IO) { Adapters.list(context).map { it to Adapters.label(context, it) } }
    }
    val act = rememberAct(changed) { error = it }
    // The chosen ones first, as samu-mobile lists them.
    val save: (List<WatchChoice>) -> Unit = { list ->
        error = null
        val sorted = list.filter { it.chosen } + list.filter { !it.chosen }
        views = sorted
        act {
            setWatchViews(sorted.filter { it.chosen }.map { it.id })
            Watch.changed(context)
        }
    }
    val decide: (() -> Unit) -> Unit = { change ->
        change()
        listed++
        Watch.changed(context)
    }
    val current by rememberUpdatedState(views)
    val step = with(LocalDensity.current) { ROW.toPx() }

    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        item { TextButton(onClick = back) { Text(tr("‹ Einstellungen")) } }
        item {
            Heading(tr("ANSICHTEN AUF DER UHR"))
            Text(
                tr("Was eine Uhr zeigt und in welcher Reihenfolge. Gilt für alle Uhren an diesem Gerät."),
                color = t.muted, fontSize = 13.sp, modifier = Modifier.padding(top = 4.dp, bottom = 4.dp),
            )
        }
        items(views, key = { "view:" + it.id }) { view ->
            val moving = dragging == view.id
            Row(
                Modifier.fillMaxWidth().height(ROW)
                    .zIndex(if (moving) 1f else 0f)
                    .graphicsLayer { translationY = if (moving) offset else 0f }
                    .background(if (moving) t.select else t.side, RoundedCornerShape(8.dp))
                    .padding(end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // The handle, for the chosen ones: dragged, the view swaps
                // with its neighbour each time it passes half of it.
                if (view.chosen) {
                    Box(
                        Modifier.width(44.dp).fillMaxHeight().pointerInput(view.id) {
                            detectDragGestures(
                                onDragStart = { dragging = view.id; offset = 0f },
                                onDragEnd = { dragging = null; offset = 0f; save(current) },
                                onDragCancel = { dragging = null; offset = 0f; save(current) },
                            ) { change, amount ->
                                change.consume()
                                offset += amount.y
                                val list = current
                                val i = list.indexOfFirst { it.id == view.id }
                                if (i < 0) return@detectDragGestures
                                val last = list.indexOfLast { it.chosen }
                                val j = when {
                                    offset > step / 2 && i < last -> i + 1
                                    offset < -step / 2 && i > 0 -> i - 1
                                    else -> return@detectDragGestures
                                }
                                views = list.toMutableList().apply { add(j, removeAt(i)) }
                                offset -= (j - i) * step
                            }
                        },
                        contentAlignment = Alignment.Center,
                    ) { Text("≡", color = t.muted, fontSize = 20.sp) }
                } else {
                    Spacer(Modifier.width(44.dp))
                }
                Text(
                    view.title, color = if (view.chosen) t.fg else t.muted, fontSize = 15.sp,
                    maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = view.chosen,
                    onCheckedChange = { on -> save(views.map { if (it.id == view.id) it.copy(chosen = on) else it }) },
                )
            }
        }
        error?.let { item { Text(it, color = t.overdue, fontSize = 13.sp) } }

        item {
            Heading(tr("ADAPTER"))
            Text(
                tr("Eine Uhr braucht eine Adapter-App auf diesem Gerät. Sie erscheint hier, sobald sie samudo anspricht, und liest und schreibt erst, wenn sie erlaubt ist."),
                color = t.muted, fontSize = 13.sp, modifier = Modifier.padding(top = 4.dp, bottom = 4.dp),
            )
        }
        if (adapters.isEmpty()) {
            item { Text(tr("Noch hat keine App angefragt."), color = t.muted, fontSize = 13.sp) }
        }
        val group = { state: String -> adapters.filter { it.first.state == state } }
        val asking = group(Adapters.ASKING)
        if (asking.isNotEmpty()) item { Text(tr("Fragt an"), color = t.muted, fontSize = 12.sp) }
        items(asking, key = { "adapter:" + it.first.name }) { (adapter, label) ->
            AdapterCard(adapter, label, dim = false) {
                TextButton(onClick = { decide { Adapters.set(context, adapter, Adapters.DISMISSED) } }) { Text(tr("Abweisen"), color = t.muted) }
                TextButton(onClick = { decide { Adapters.set(context, adapter, Adapters.ALLOWED) } }) { Text(tr("Erlauben")) }
            }
        }
        val allowed = group(Adapters.ALLOWED)
        if (allowed.isNotEmpty()) item { Text(tr("Erlaubt"), color = t.muted, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp)) }
        items(allowed, key = { "adapter:" + it.first.name }) { (adapter, label) ->
            AdapterCard(adapter, label, dim = false, notes = { on -> decide { Adapters.setNotes(context, adapter, on) } }) {
                TextButton(onClick = { decide { Adapters.set(context, adapter, Adapters.DISMISSED) } }) { Text(tr("Entziehen"), color = t.overdue) }
            }
        }
        val dismissed = group(Adapters.DISMISSED)
        if (dismissed.isNotEmpty()) item { Text(tr("Abgewiesen"), color = t.muted, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp)) }
        items(dismissed, key = { "adapter:" + it.first.name }) { (adapter, label) ->
            AdapterCard(adapter, label, dim = true) {
                TextButton(onClick = { decide { Adapters.forget(context, adapter) } }) { Text(tr("Vergessen"), color = t.muted) }
                TextButton(onClick = { decide { Adapters.set(context, adapter, Adapters.ALLOWED) } }) { Text(tr("Erlauben")) }
            }
        }
        item { Spacer(Modifier.heightIn(min = 96.dp)) }
    }
}

/**
 * One adapter: the app's name, its package, the fingerprint in groups of
 * four. With [notes], an allowed one: the switch that lets it read notes
 * and comments too (ADR 0154 §14).
 */
@Composable
private fun AdapterCard(
    adapter: Adapter,
    label: String,
    dim: Boolean,
    notes: ((Boolean) -> Unit)? = null,
    buttons: @Composable () -> Unit,
) {
    val t = LocalTokens.current
    Column(Modifier.fillMaxWidth().background(t.side, RoundedCornerShape(8.dp)).padding(14.dp, 10.dp, 6.dp, 2.dp)) {
        Text(label, color = if (dim) t.muted else t.fg, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        if (label != adapter.name) Text(adapter.name, color = t.muted, fontSize = 12.sp)
        Text(
            tr("Signatur (SHA-256)") + "\n" + adapter.fingerprint.chunked(4).joinToString(" "),
            color = t.muted, fontSize = 11.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.padding(top = 4.dp, end = 8.dp),
        )
        if (notes != null) {
            Row(Modifier.fillMaxWidth().padding(top = 6.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(tr("Notizen zeigen"), color = t.fg, fontSize = 14.sp)
                    Text(tr("Notiz und Kommentare einer Aufgabe, gekürzt. Sie verlassen damit das Handy."), color = t.muted, fontSize = 12.sp)
                }
                Switch(checked = adapter.notes, onCheckedChange = notes)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { buttons() }
    }
}
