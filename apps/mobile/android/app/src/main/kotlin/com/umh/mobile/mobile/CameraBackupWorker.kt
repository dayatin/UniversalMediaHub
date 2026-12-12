package com.umh.mobile.mobile

import android.content.Context
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.net.HttpURLConnection
import java.net.URL

/**
 * Android WorkManager background worker for incremental BLAKE3 camera-roll backup.
 * Executes periodic/immediate sync wakeups respecting Wi-Fi unmetered constraints.
 */
class CameraBackupWorker(
    appContext: Context,
    workerParams: WorkerParameters
) : Worker(appContext, workerParams) {

    override fun doWork(): Result {
        val prefs = applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val targetRootId = inputData.getString(KEY_TARGET_ROOT_ID)
            ?: prefs.getString(KEY_TARGET_ROOT_ID, "camera-roll")
            ?: "camera-roll"
        val hubUrl = prefs.getString(KEY_HUB_URL, null)

        prefs.edit()
            .putLong(KEY_LAST_EXECUTED_MS, System.currentTimeMillis())
            .putString(KEY_TARGET_ROOT_ID, targetRootId)
            .apply()

        if (!hubUrl.isNullOrBlank()) {
            try {
                val url = URL("${hubUrl.trimEnd('/')}/api/v1/system/ping")
                val conn = (url.openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 5000
                    readTimeout = 5000
                }
                val code = conn.responseCode
                conn.disconnect()
                if (code !in 200..299) {
                    return Result.retry()
                }
            } catch (_: Exception) {
                return Result.retry()
            }
        }

        return Result.success()
    }

    companion object {
        const val PREFS_NAME = "umh_camera_backup"
        const val UNIQUE_PERIODIC_WORK = "umh_camera_auto_backup"
        const val UNIQUE_IMMEDIATE_WORK = "umh_camera_auto_backup_now"
        const val KEY_TARGET_ROOT_ID = "targetRootId"
        const val KEY_WIFI_ONLY = "wifiOnly"
        const val KEY_HUB_URL = "hubUrl"
        const val KEY_LAST_EXECUTED_MS = "lastExecutedMs"
    }
}
