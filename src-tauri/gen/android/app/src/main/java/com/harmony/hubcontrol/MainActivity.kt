package com.harmony.hubcontrol

import android.content.Context
import android.graphics.Color
import android.os.Bundle
import android.view.KeyEvent
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.graphics.ColorUtils
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding

class MainActivity : TauriActivity() {
  /** Lets the native side check `https` Hubs against the system's certificates (src/android.rs). */
  private external fun initTls(context: Context)

  private var remoteKeys: RemoteKeys? = null
  private val localNetwork = LocalNetwork(this)

  override fun onCreate(savedInstanceState: Bundle?) {
    // Before the native side starts: it makes its TLS verifier at once.
    initTls(applicationContext)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    keepClearOfSystemBars(findViewById(android.R.id.content))
    // Not when Android makes the activity again: the page still has its button.
    if (savedInstanceState == null) localNetwork.ask()
  }

  override fun onResume() {
    super.onResume()
    localNetwork.check()
  }

  override fun onWebViewCreate(webView: WebView) {
    onBackPressedDispatcher.addCallback(this, goBack(webView))
    webView.addJavascriptInterface(Page(), "harmonyNgActivity")
    remoteKeys = RemoteKeys(webView)
    localNetwork.attach(webView)
  }

  override fun dispatchKeyEvent(event: KeyEvent) =
    remoteKeys?.take(event) == true || super.dispatchKeyEvent(event)

  /** What the page may call (src/main.ts). */
  private inner class Page {
    /** Puts the colour behind the page around it too (src/canvas.ts). */
    @JavascriptInterface
    fun showCanvas(red: Int, green: Int, blue: Int) {
      val canvas = Color.rgb(red, green, blue)
      val light = ColorUtils.calculateLuminance(canvas) > 0.5
      runOnUiThread {
        window.decorView.setBackgroundColor(canvas)
        WindowCompat.getInsetsController(window, window.decorView).apply {
          isAppearanceLightStatusBars = light
          isAppearanceLightNavigationBars = light
        }
      }
    }
  }

  /**
   * The page keeps clear of the system bars, the camera cutout and the keyboard: the web app does
   * not ask to be drawn behind them, so its own safe area is empty.
   */
  private fun keepClearOfSystemBars(content: View) {
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val covered = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.updatePadding(covered.left, covered.top, covered.right, covered.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  /**
   * Back closes the sheet, dialog or menu on top (src/back.ts), else goes back in the page's
   * history. From the first page it leaves the app running behind, as the system does since
   * Android 12: closing it would only make the next start slower.
   */
  private fun goBack(webView: WebView) = object : OnBackPressedCallback(true) {
    override fun handleOnBackPressed() {
      webView.evaluateJavascript("window.__HARMONY_NG_BACK__?.() ?? false") { closed ->
        when {
          closed == "true" -> Unit
          webView.canGoBack() -> webView.goBack()
          else -> moveTaskToBack(true)
        }
      }
    }
  }

  private companion object {
    init {
      System.loadLibrary("harmony_ng_app")
    }
  }
}
