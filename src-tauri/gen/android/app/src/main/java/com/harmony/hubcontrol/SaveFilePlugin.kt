package com.harmony.hubcontrol

import android.app.Activity
import android.content.Intent
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import androidx.core.net.toUri
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import kotlin.concurrent.thread

@InvokeArg
class CreateArgs {
  lateinit var name: String
}

@InvokeArg
class DeleteArgs {
  lateinit var uri: String
}

/**
 * Makes a document where the user chooses in the system's picker: src/save_file/android.rs writes
 * it. The page cannot call these commands.
 */
@TauriPlugin
class SaveFilePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun create(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      // Any other type may add its own extension to the name.
      .setType("application/octet-stream")
      .putExtra(Intent.EXTRA_TITLE, invoke.parseArgs(CreateArgs::class.java).name)
    // Some TV boxes have no picker.
    orReject(invoke) { startActivityForResult(invoke, intent, "created") }
  }

  /** Answers nothing when the user went back. */
  @ActivityCallback
  fun created(invoke: Invoke, result: ActivityResult) {
    val uri = result.data?.data ?: return invoke.resolve()
    // Off the main thread: the document may be on a network.
    thread {
      orReject(invoke) {
        val document = try {
          activity.contentResolver.openFileDescriptor(uri, "wt")!!
        } catch (error: Exception) {
          DocumentsContract.deleteDocument(activity.contentResolver, uri)
          throw error
        }
        invoke.resolve(JSObject().put("uri", uri.toString()).put("fd", document.detachFd()))
      }
    }
  }

  @Command
  fun delete(invoke: Invoke) {
    val uri = invoke.parseArgs(DeleteArgs::class.java).uri.toUri()
    thread {
      orReject(invoke) {
        DocumentsContract.deleteDocument(activity.contentResolver, uri)
        invoke.resolve()
      }
    }
  }

  private fun orReject(invoke: Invoke, action: () -> Unit) {
    try {
      action()
    } catch (error: Exception) {
      invoke.reject(error.javaClass.simpleName)
    }
  }
}
