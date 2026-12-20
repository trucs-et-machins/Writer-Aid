package dev.writeraid.app

import android.content.Context
import android.util.Log
import android.view.inputmethod.EditorInfo

/**
 * Asks the keyboard not to learn from the writing: `IME_FLAG_NO_PERSONALIZED_LEARNING` on every
 * input connection the WebView opens (the editor, titles, notes, captures).
 *
 * Wry's `RustWebView` calls [apply] from `onCreateInputConnection`, which the build adds through
 * `WRY_RUSTWEBVIEW_CLASS_EXTENSION` in `.cargo/config.toml`. It follows `keyboard_learning` in
 * [LocalSettings]: only `"allowed"` drops the flag; missing or unreadable asks. Read each time a
 * field takes the keyboard.
 * Suggestions and autocorrect stay as they are: the flag only asks the keyboard not to save
 * typed words to its personal dictionary or learning. Keyboards are free to ignore it.
 */
internal object KeyboardPrivacy {
  private const val KEY = "keyboard_learning"
  private const val TAG = "WaKeyboard"

  /** Adds the no-learning flag to [info] unless the writer turned the request off. */
  fun apply(context: Context, info: EditorInfo) {
    if (LocalSettings.read(context)?.optString(KEY) != "allowed") {
      info.imeOptions = info.imeOptions or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
    }
    if (BuildConfig.DEBUG) {
      Log.d(TAG, "imeOptions=0x" + Integer.toHexString(info.imeOptions) +
        " inputType=0x" + Integer.toHexString(info.inputType))
    }
  }
}
