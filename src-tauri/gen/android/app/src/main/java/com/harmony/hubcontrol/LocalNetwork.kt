package com.harmony.hubcontrol

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission

/**
 * Access to the local network, which the user has to allow since Android 17: without it, the page
 * holds back all it asks of a Hub (src/local-network.ts).
 */
class LocalNetwork(private val activity: ComponentActivity) {
  /** Its answer is read in [check], as the one given in the settings. */
  private val prompt = activity.registerForActivityResult(RequestPermission()) {}

  /** The page that waits for the access. */
  @Volatile private var waiting: WebView? = null

  fun attach(webView: WebView) = webView.addJavascriptInterface(Page(webView), "harmonyNgNetwork")

  /** Shows nothing if the user refused twice. */
  fun ask() {
    if (!allowed()) prompt.launch(PERMISSION)
  }

  /** The app is in front again: the user may have allowed it. */
  fun check() {
    if (!allowed()) return
    val page = waiting ?: return
    // Once: the app may be in front again before the page has asked.
    waiting = null
    page.reload()
  }

  private fun allowed() = Build.VERSION.SDK_INT < Build.VERSION_CODES.CINNAMON_BUN ||
    activity.checkSelfPermission(PERMISSION) == PackageManager.PERMISSION_GRANTED

  /** What the page may call. */
  private inner class Page(private val webView: WebView) {
    @JavascriptInterface
    fun isAllowed() = allowed().also { waiting = if (it) null else webView }

    /** The prompt again if Android still shows it after a refusal, else the app's settings. */
    @JavascriptInterface
    fun ask() = activity.runOnUiThread {
      if (activity.shouldShowRequestPermissionRationale(PERMISSION)) {
        this@LocalNetwork.ask()
      } else {
        val app = Uri.fromParts("package", activity.packageName, null)
        activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
      }
    }
  }

  private companion object {
    const val PERMISSION = Manifest.permission.ACCESS_LOCAL_NETWORK
  }
}
