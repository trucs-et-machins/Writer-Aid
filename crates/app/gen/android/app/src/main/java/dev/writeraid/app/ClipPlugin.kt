package dev.writeraid.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class WriteArgs {
  var text: String = ""
  var html: String? = null
}

/**
 * Copies for Rust only (`shell/clipboard.rs`; no capability grants it to the WebView), marked
 * sensitive (ADR 0034): from Android 13 the system shows no preview of the text, and keyboards
 * are asked to hide it. The mark is only a request, and older versions ignore it. Never logs.
 */
@TauriPlugin
class ClipPlugin(private val activity: Activity) : Plugin(activity) {
  /** `{text, html?}` in, nothing out. */
  @Command
  fun write(invoke: Invoke) {
    val args = invoke.parseArgs(WriteArgs::class.java)
    val html = args.html
    val clip = if (html == null) {
      ClipData.newPlainText("", args.text)
    } else {
      ClipData.newHtmlText("", args.text, html)
    }
    clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
    try {
      val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
      clipboard.setPrimaryClip(clip)
      invoke.resolve()
    } catch (_: RuntimeException) {
      invoke.reject("not copied")
    }
  }

  private companion object {
    /** `ClipDescription.EXTRA_IS_SENSITIVE`, a constant only since Android 13. */
    const val SENSITIVE = "android.content.extra.IS_SENSITIVE"
  }
}
