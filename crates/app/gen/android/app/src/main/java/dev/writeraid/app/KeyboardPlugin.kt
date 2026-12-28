package dev.writeraid.app

import android.app.Activity
import android.content.Context
import android.content.pm.ApplicationInfo
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Tells Rust (`shell/keyboard.rs`; no capability grants it to the WebView) which keyboard is in
 * use, so Settings can say whether it came with the phone. The `<queries>` entry of the manifest
 * makes keyboards visible; no permission is needed. Nothing is stored or logged.
 */
@TauriPlugin
class KeyboardPlugin(private val activity: Activity) : Plugin(activity) {
  /** `{keyboard: {name, built_in}}`, or `{}` if the system does not say. */
  @Command
  fun current(invoke: Invoke) {
    val answer = JSObject()
    try {
      find()?.let { answer.put("keyboard", it) }
    } catch (_: RuntimeException) {
      // Unknown is an answer: Settings then shows no line.
    }
    invoke.resolve(answer)
  }

  private fun find(): JSObject? {
    val id = Settings.Secure.getString(
      activity.contentResolver,
      Settings.Secure.DEFAULT_INPUT_METHOD,
    ) ?: return null
    val manager = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
    val info = manager.enabledInputMethodList.firstOrNull { it.id == id } ?: return null
    val flags = info.serviceInfo.applicationInfo.flags
    return JSObject()
      .put("name", info.loadLabel(activity.packageManager).toString())
      .put("built_in", flags and ApplicationInfo.FLAG_SYSTEM != 0)
  }
}
