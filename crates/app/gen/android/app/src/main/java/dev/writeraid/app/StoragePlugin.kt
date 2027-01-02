package dev.writeraid.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Shared storage for Rust (`shell/storage.rs`; no capability grants it to the WebView), for a
 * sync folder the writer opts in to (ADR 0042): whether "All files access" is on, which
 * storages are mounted, and the system screen where the writer turns it on. Android 10 has no
 * such access. Nothing is stored or logged.
 */
@TauriPlugin
class StoragePlugin(private val activity: Activity) : Plugin(activity) {
  /**
   * `{access: "too_old" | "off" | "on", volumes: [{path, name, removable}]}`; volumes only when
   * on. Rejected if the system fails to say, so that no failure reads as "off".
   */
  @Command
  fun status(invoke: Invoke) {
    try {
      invoke.resolve(find())
    } catch (_: RuntimeException) {
      invoke.reject("no answer")
    }
  }

  /** Opens "All files access", for this app if the phone can. Done once the screen is started. */
  @Command
  fun ask(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
      return invoke.reject("too old")
    }
    val own = Intent(
      Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
      Uri.fromParts("package", activity.packageName, null),
    )
    if (open(own) || open(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))) {
      invoke.resolve()
    } else {
      invoke.reject("not opened")
    }
  }

  private fun open(screen: Intent): Boolean =
    try {
      activity.startActivity(screen)
      true
    } catch (_: RuntimeException) {
      false
    }

  private fun find(): JSObject {
    val volumes = JSArray()
    val answer = JSObject().put("volumes", volumes)
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
      return answer.put("access", "too_old")
    }
    if (!Environment.isExternalStorageManager()) {
      return answer.put("access", "off")
    }
    val manager = activity.getSystemService(Context.STORAGE_SERVICE) as StorageManager
    // The phone's own storage first; read-only and unmounted ones are left out.
    for (volume in manager.storageVolumes.sortedByDescending { it.isPrimary }) {
      val directory = volume.directory
      if (volume.state == Environment.MEDIA_MOUNTED && directory != null) {
        volumes.put(
          JSObject()
            .put("path", directory.absolutePath)
            .put("name", volume.getDescription(activity))
            .put("removable", volume.isRemovable),
        )
      }
    }
    return answer.put("access", "on")
  }
}
