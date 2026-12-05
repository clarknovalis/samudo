// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package de.samudo.app

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.database.Cursor
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest

/**
 * The channel of the watch contract (ADR 0154 §9): `index`, `view`, `task`
 * and `apply` as the `call` methods of `content://<app id>.watch`. The request
 * is the call's `arg`, a JSON text; the answer is the text under [JSON] in
 * the bundle. What the texts say is `samu-mobile`'s (§12); this class only
 * asks who calls and passes them through.
 *
 * Exported without a permission, because an adapter is any app its user
 * chose: each call is checked against the adapters the user allowed
 * ([Adapters], §10). One that is not allowed gets the error `not_allowed`
 * and is listed in the settings.
 */
class WatchProvider : ContentProvider() {
    override fun onCreate(): Boolean = true

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle? {
        val context = context ?: return null
        if (method != INDEX && method != VIEW && method != TASK && method != APPLY) return null
        val samu = Store.get(context)
        val caller = callingPackage?.let { Adapters.identify(context, it) }
        val kept = caller?.let { Adapters.allowed(context, it) }
        if (caller == null || kept == null) {
            Log.i("samu", "watch: $method refused for ${caller?.name ?: "an unnamed caller"}")
            if (caller != null && Adapters.asks(context, caller)) redrawApp()
            return answer(samu.watchNotAllowed())
        }
        val text = when (method) {
            INDEX -> samu.watchIndex()
            VIEW -> samu.watchView(arg.orEmpty(), kept.notes)
            TASK -> samu.watchTask(arg.orEmpty(), kept.notes)
            else -> samu.watchApply(caller.name, arg.orEmpty()).also { applied(context) }
        }
        return answer(text)
    }

    /** As after a tap in the app: sync, widgets, reminders, the clock's notice. */
    private fun applied(context: Context) {
        CoroutineScope(Dispatchers.IO).launch {
            Sync.afterChange(context)
            Reminders.arm(context)
            Clocking.refresh(context)
            Widgets.refresh(context)
            redrawApp()
        }
    }

    private fun answer(text: String) = Bundle().apply { putString(JSON, text) }

    // The contract has no rows to query and none to write.
    override fun query(uri: Uri, projection: Array<String>?, selection: String?, selectionArgs: Array<String>?, sortOrder: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<String>?): Int = 0

    companion object {
        const val INDEX = "index"
        const val VIEW = "view"
        const val TASK = "task"
        const val APPLY = "apply"
        const val JSON = "json"
    }
}

object Watch {
    fun uri(context: Context): Uri = Uri.parse("content://${context.packageName}.watch")

    /**
     * Tells whoever observes the provider's address that `index` may answer
     * something else now (ADR 0154 §9): after a sync, a change, a new
     * selection of views. It says nothing but that.
     */
    fun changed(context: Context) {
        runCatching { context.contentResolver.notifyChange(uri(context), null) }
            .onFailure { Log.w("samu", "watch: not notified: $it") }
    }
}

/**
 * An app that called the provider: its package and its signature's SHA-256.
 * [notes] says that it may read notes and comments as well (ADR 0154 §14),
 * which only an allowed one can be given.
 */
data class Adapter(
    val name: String,
    val fingerprint: String,
    val state: String = Adapters.ASKING,
    val seen: Long = 0,
    val notes: Boolean = false,
)

/**
 * The adapters of this phone (ADR 0154 §10): who asked, who is allowed, who
 * was dismissed. Kept per phone in the app's preferences, not in an
 * account's database, like the language. An adapter is its package *and*
 * its signature: the same package signed with another key is another
 * caller and asks anew.
 */
object Adapters {
    const val ASKING = "asking"
    const val ALLOWED = "allowed"
    const val DISMISSED = "dismissed"

    private const val PREFS = "samu"
    private const val KEY = "watch_adapters"

    /** Any app can call, so those that only asked are not kept without end. */
    private const val MOST_ASKING = 20

    /** Who [name] is, by the certificates that sign it now; null if it cannot be read. */
    fun identify(context: Context, name: String): Adapter? = runCatching {
        val manager = context.packageManager
        val signatures = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            manager.getPackageInfo(name, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo?.apkContentsSigners
        } else {
            @Suppress("DEPRECATION")
            manager.getPackageInfo(name, PackageManager.GET_SIGNATURES).signatures
        }
        val prints = signatures.orEmpty().map { signature ->
            MessageDigest.getInstance("SHA-256").digest(signature.toByteArray()).joinToString("") { "%02x".format(it) }
        }.sorted()
        if (prints.isEmpty()) null else Adapter(name, prints.joinToString("+"))
    }.getOrNull()

    @Synchronized
    fun list(context: Context): List<Adapter> = runCatching {
        val kept = JSONArray(prefs(context).getString(KEY, null) ?: "[]")
        (0 until kept.length()).map { i ->
            val o = kept.getJSONObject(i)
            Adapter(o.getString("name"), o.getString("fingerprint"), o.getString("state"), o.optLong("seen"), o.optBoolean("notes"))
        }
    }.getOrDefault(emptyList())

    /** [caller] as it is kept, with what it may read, if it is allowed; else null. */
    fun allowed(context: Context, caller: Adapter): Adapter? =
        list(context).firstOrNull { it.same(caller) && it.state == ALLOWED }

    /** Notes a caller that is not allowed; true when it was not listed before. */
    @Synchronized
    fun asks(context: Context, caller: Adapter): Boolean {
        val kept = list(context)
        if (kept.any { it.same(caller) }) return false
        val asking = kept.filter { it.state == ASKING }.sortedBy { it.seen }
        val dropped = asking.take((asking.size + 1 - MOST_ASKING).coerceAtLeast(0))
        // A new signature of a package leaves no older one behind (§10).
        val rest = kept.filter { it.name != caller.name && it !in dropped }
        write(context, rest + caller.copy(state = ASKING, seen = System.currentTimeMillis(), notes = false))
        return true
    }

    /** A new state ends the reading of notes: who is allowed again is asked again. */
    @Synchronized
    fun set(context: Context, adapter: Adapter, state: String) {
        write(context, list(context).map { if (it.same(adapter)) it.copy(state = state, notes = false) else it })
    }

    /** Whether an allowed adapter reads notes and comments (ADR 0154 §14). */
    @Synchronized
    fun setNotes(context: Context, adapter: Adapter, notes: Boolean) {
        write(context, list(context).map { if (it.same(adapter) && it.state == ALLOWED) it.copy(notes = notes) else it })
    }

    @Synchronized
    fun forget(context: Context, adapter: Adapter) {
        write(context, list(context).filter { !it.same(adapter) })
    }

    /** The app's name as the launcher shows it; its package if it is gone. */
    fun label(context: Context, adapter: Adapter): String = runCatching {
        val manager = context.packageManager
        manager.getApplicationLabel(manager.getApplicationInfo(adapter.name, 0)).toString()
    }.getOrDefault(adapter.name)

    private fun Adapter.same(other: Adapter) = name == other.name && fingerprint == other.fingerprint

    private fun write(context: Context, adapters: List<Adapter>) {
        val kept = JSONArray()
        adapters.forEach {
            kept.put(
                JSONObject().put("name", it.name).put("fingerprint", it.fingerprint).put("state", it.state)
                    .put("seen", it.seen).put("notes", it.notes),
            )
        }
        prefs(context).edit().putString(KEY, kept.toString()).commit()
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
