package com.harmony.hubcontrol

import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.webkit.JavascriptInterface
import android.webkit.WebView

/** The phone's volume keys for the remote on screen, and a tick for its keys (src/remote.ts). */
class RemoteKeys(private val webView: WebView) {
  @Volatile private var remoteShown = false

  /** The keys whose press the remote has: it also gets their release, wherever the page went. */
  private val taken = mutableSetOf<Int>()

  init {
    webView.addJavascriptInterface(this, "harmonyNgRemote")
  }

  @JavascriptInterface
  fun showRemote(shown: Boolean) {
    remoteShown = shown
  }

  /** Follows the system's touch feedback setting, and needs no permission. */
  @JavascriptInterface
  fun tick() {
    webView.post { webView.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) }
  }

  /** Whether the remote takes this key; else it is the system's. */
  fun take(event: KeyEvent): Boolean {
    val key = PAGE_KEYS[event.keyCode] ?: return false
    if (event.action == KeyEvent.ACTION_UP) {
      return taken.remove(event.keyCode).also { if (it) send("keyup", key) }
    }
    // The system repeats a held key: the page times its own repeat, as for a key on screen.
    if (event.repeatCount > 0) return event.keyCode in taken
    // Its last release may have gone to another window.
    taken -= event.keyCode
    if (!remoteShown) return false
    taken += event.keyCode
    send("keydown", key)
    return true
  }

  private fun send(type: String, key: String) =
    webView.evaluateJavascript("window.__HARMONY_NG_VOLUME__?.('$type', '$key')", null)

  private companion object {
    /** By the names the web app listens to (app/ui, Keypad.svelte). */
    val PAGE_KEYS = mapOf(
      KeyEvent.KEYCODE_VOLUME_UP to "AudioVolumeUp",
      KeyEvent.KEYCODE_VOLUME_DOWN to "AudioVolumeDown",
      KeyEvent.KEYCODE_VOLUME_MUTE to "AudioVolumeMute"
    )
  }
}
