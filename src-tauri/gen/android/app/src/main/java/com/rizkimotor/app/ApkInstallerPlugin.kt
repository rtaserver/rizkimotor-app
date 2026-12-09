package com.rizkimotor.app

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

private const val APK_NAME = "rizkimotor-update.apk"
private const val INSTALL_PERMISSION =
  "Izinkan pemasangan dari aplikasi ini dulu, lalu tekan tombol pembaruan lagi."

@TauriPlugin
class ApkInstallerPlugin(private val activity: Activity) : Plugin(activity) {

  private fun canInstall(): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()

  // Buka pengaturan "Pasang aplikasi tak dikenal" untuk aplikasi ini.
  private fun openInstallSettings() {
    val intent = Intent(
      Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
      Uri.parse("package:${activity.packageName}")
    )
    intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    activity.startActivity(intent)
  }

  @Command
  fun prepare(invoke: Invoke) {
    if (!canInstall()) {
      openInstallSettings()
      invoke.reject(INSTALL_PERMISSION)
      return
    }
    val file = File(activity.cacheDir, APK_NAME)
    // Sisa unduhan lama dibuang agar pemasang tidak membaca berkas yang rusak.
    if (file.exists() && !file.delete()) {
      invoke.reject("Berkas pembaruan lama tidak bisa dihapus. Kosongkan penyimpanan lalu coba lagi.")
      return
    }
    invoke.resolve(JSObject().put("path", file.absolutePath))
  }

  @Command
  fun installApk(invoke: Invoke) {
    val file = File(invoke.getArgs().optString("path", ""))
    if (!file.isFile || file.length() == 0L) {
      invoke.reject("Berkas APK tidak ditemukan. Unduh ulang pembaruan.")
      return
    }
    if (!canInstall()) {
      openInstallSettings()
      invoke.reject(INSTALL_PERMISSION)
      return
    }
    try {
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
      val intent = Intent(Intent.ACTION_VIEW)
      intent.setDataAndType(uri, "application/vnd.android.package-archive")
      intent.clipData = ClipData.newRawUri("", uri)
      intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      intent.putExtra(Intent.EXTRA_NOT_UNKNOWN_SOURCE, true)
      activity.startActivity(intent)
      invoke.resolve()
    } catch (error: Exception) {
      invoke.reject("Pemasang APK tidak bisa dibuka: ${error.message ?: "galat tidak dikenal"}")
    }
  }
}
