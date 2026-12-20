package dev.writeraid.app

import android.content.Context
import java.io.File
import org.json.JSONObject

/**
 * This device's settings file, which the Rust side writes and Kotlin only reads: the privacy
 * shield and the keyboard's no-learning request follow it before and after Rust runs.
 */
internal object LocalSettings {
  /**
   * The settings file below the app's data folder, as `Paths::settings` in Rust has it; a
   * Rust test (`paths.rs`) fails when the two differ.
   */
  private val SETTINGS = listOf("v2", "local", "settings.json")

  /**
   * The saved settings: `null` when nothing is saved yet, an empty object when the file cannot
   * be read, so every caller falls back to its safe default.
   */
  fun read(context: Context): JSONObject? {
    val file = file(context)
    if (!file.isFile) {
      return null
    }
    return runCatching { JSONObject(file.readText()) }.getOrDefault(JSONObject())
  }

  /**
   * `<data dir>/[dev/]v2/local/settings.json`: Tauri's `app_data_dir()` is the app's data
   * folder (`/data/user/0/dev.writeraid.app`), and debug builds keep everything under `dev/`.
   */
  private fun file(context: Context): File {
    val root = if (BuildConfig.DEBUG) File(context.dataDir, "dev") else context.dataDir
    return SETTINGS.fold(root) { folder, part -> File(folder, part) }
  }
}
