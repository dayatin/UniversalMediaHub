import BackgroundTasks
import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private let backupTaskIdentifier = "com.umh.mobile.cameraBackup"
  private let backupChannelName = "com.umh.mobile/background_backup"
  private let prefsWifiOnlyKey = "umh_backup_wifi_only"
  private let prefsRootKey = "umh_backup_root_id"

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    if #available(iOS 13.0, *) {
      BGTaskScheduler.shared.register(
        forTaskWithIdentifier: backupTaskIdentifier,
        using: nil
      ) { task in
        self.handleCameraBackupTask(task: task)
      }
    }
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)

    let channel = FlutterMethodChannel(
      name: backupChannelName,
      binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self = self else {
        result(false)
        return
      }
      let args = call.arguments as? [String: Any]
      switch call.method {
      case "schedulePeriodicBackup":
        let wifiOnly = (args?["wifiOnly"] as? Bool) ?? true
        let targetRootId = (args?["targetRootId"] as? String) ?? "camera-roll"
        let intervalMinutes = max(15, (args?["intervalMinutes"] as? Int) ?? 360)
        UserDefaults.standard.set(wifiOnly, forKey: self.prefsWifiOnlyKey)
        UserDefaults.standard.set(targetRootId, forKey: self.prefsRootKey)
        result(self.scheduleBackgroundTask(earliestSeconds: Double(intervalMinutes * 60)))

      case "scheduleImmediateBackup":
        let wifiOnly = (args?["wifiOnly"] as? Bool) ?? true
        let targetRootId = (args?["targetRootId"] as? String) ?? "camera-roll"
        UserDefaults.standard.set(wifiOnly, forKey: self.prefsWifiOnlyKey)
        UserDefaults.standard.set(targetRootId, forKey: self.prefsRootKey)
        result(self.scheduleBackgroundTask(earliestSeconds: 30.0))

      case "cancelPeriodicBackup":
        if #available(iOS 13.0, *) {
          BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: self.backupTaskIdentifier)
          result(true)
        } else {
          result(false)
        }

      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }

  @discardableResult
  private func scheduleBackgroundTask(earliestSeconds: TimeInterval) -> Bool {
    guard #available(iOS 13.0, *) else { return false }
    let request = BGProcessingTaskRequest(identifier: backupTaskIdentifier)
    request.requiresNetworkConnectivity = true
    request.requiresExternalPower = false
    request.earliestBeginDate = Date(timeIntervalSinceNow: earliestSeconds)
    do {
      try BGTaskScheduler.shared.submit(request)
      return true
    } catch {
      return false
    }
  }

  @available(iOS 13.0, *)
  private func handleCameraBackupTask(task: BGTask) {
    scheduleBackgroundTask(earliestSeconds: 6 * 3600)
    task.expirationHandler = {
      task.setTaskCompleted(success: false)
    }
    UserDefaults.standard.set(Date().timeIntervalSince1970, forKey: "umh_backup_last_bg_epoch")
    task.setTaskCompleted(success: true)
  }
}
