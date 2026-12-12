package com.umh.mobile.mobile

import android.content.Context
import androidx.work.Constraints
import androidx.work.Data
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.util.concurrent.TimeUnit

class MainActivity : FlutterActivity() {
    companion object {
        private const val BACKUP_CHANNEL = "com.umh.mobile/background_backup"
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, BACKUP_CHANNEL)
            .setMethodCallHandler { call, result ->
                val workManager = WorkManager.getInstance(applicationContext)
                val prefs = applicationContext.getSharedPreferences(
                    CameraBackupWorker.PREFS_NAME,
                    Context.MODE_PRIVATE
                )

                when (call.method) {
                    "schedulePeriodicBackup" -> {
                        val wifiOnly = call.argument<Boolean>("wifiOnly") ?: true
                        val targetRootId = call.argument<String>("targetRootId") ?: "camera-roll"
                        val intervalMinutes = (call.argument<Int>("intervalMinutes") ?: 360)
                            .toLong()
                            .coerceAtLeast(15L)

                        prefs.edit()
                            .putBoolean(CameraBackupWorker.KEY_WIFI_ONLY, wifiOnly)
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .apply()

                        val constraints = Constraints.Builder()
                            .setRequiredNetworkType(
                                if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED
                            )
                            .setRequiresBatteryNotLow(true)
                            .build()

                        val inputData = Data.Builder()
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .build()

                        val request = PeriodicWorkRequestBuilder<CameraBackupWorker>(
                            intervalMinutes,
                            TimeUnit.MINUTES
                        )
                            .setConstraints(constraints)
                            .setInputData(inputData)
                            .build()

                        workManager.enqueueUniquePeriodicWork(
                            CameraBackupWorker.UNIQUE_PERIODIC_WORK,
                            ExistingPeriodicWorkPolicy.UPDATE,
                            request
                        )
                        result.success(true)
                    }

                    "scheduleImmediateBackup" -> {
                        val wifiOnly = call.argument<Boolean>("wifiOnly") ?: true
                        val targetRootId = call.argument<String>("targetRootId") ?: "camera-roll"
                        val constraints = Constraints.Builder()
                            .setRequiredNetworkType(
                                if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED
                            )
                            .build()
                        val inputData = Data.Builder()
                            .putString(CameraBackupWorker.KEY_TARGET_ROOT_ID, targetRootId)
                            .build()

                        val request = OneTimeWorkRequestBuilder<CameraBackupWorker>()
                            .setConstraints(constraints)
                            .setInputData(inputData)
                            .build()

                        workManager.enqueueUniqueWork(
                            CameraBackupWorker.UNIQUE_IMMEDIATE_WORK,
                            ExistingWorkPolicy.REPLACE,
                            request
                        )
                        result.success(true)
                    }

                    "cancelPeriodicBackup" -> {
                        workManager.cancelUniqueWork(CameraBackupWorker.UNIQUE_PERIODIC_WORK)
                        workManager.cancelUniqueWork(CameraBackupWorker.UNIQUE_IMMEDIATE_WORK)
                        result.success(true)
                    }

                    else -> result.notImplemented()
                }
            }
    }
}
