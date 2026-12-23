package com.harmony.hubcontrol

import android.app.Activity
import android.content.Context
import android.net.wifi.WifiManager
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Android drops the multicast answers of the Hubs unless an app holds this lock, which costs
 * battery: src/android.rs holds it during a search only. The page cannot call these commands.
 */
@TauriPlugin
class MulticastPlugin(activity: Activity) : Plugin(activity) {
  /**
   * Counts its holders, so two searches at a time do not end each other's. None without Wi-Fi, as
   * on some TV boxes, where no answer is dropped either.
   */
  private val lock =
    (activity.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager)
      ?.createMulticastLock("hub-discovery")

  @Command
  fun acquire(invoke: Invoke) {
    lock?.acquire()
    invoke.resolve()
  }

  @Command
  fun release(invoke: Invoke) {
    lock?.release()
    invoke.resolve()
  }
}
