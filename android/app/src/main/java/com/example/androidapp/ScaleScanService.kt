package com.example.androidapp

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.bluetooth.BluetoothManager
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.ParcelUuid
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.util.Locale
import java.util.concurrent.Executors

/**
 * Foreground service that listens for Xiaomi S400 BLE (`0xFE95`) advertisements when triggered
 * from the Home Screen Scale Widget, delegates decryption/assembly/persistence to the Rust JNI
 * library, and stops itself cleanly once saved, stopped, or timed out.
 */
class ScaleScanService : Service() {

    enum class Status {
        IDLE,
        LISTENING,
        LOCKED,
        SAVED,
        ERROR,
    }

    companion object {
        const val ACTION_START = "com.example.androidapp.ACTION_START_SCAN"
        const val ACTION_STOP = "com.example.androidapp.ACTION_STOP_SCAN"
        private const val CHANNEL_ID = "scale_scan_channel"
        private const val NOTIF_ID = 4102
        private const val TIMEOUT_SEC = 90

        init {
            try {
                System.loadLibrary("androidapp")
            } catch (_: Throwable) {
            }
        }

        @Volatile var status: Status = Status.IDLE
        @Volatile var liveWeightKg: Double? = null
        @Volatile var summaryText: String = ""
        @Volatile var detailText: String = ""
        @Volatile var secondsLeft: Int = TIMEOUT_SEC
        @Volatile var lastSavedAtMs: Long = 0L

        fun isActive(): Boolean = status == Status.LISTENING || status == Status.LOCKED
    }

    private external fun nativeResetWidgetAssembler()
    private external fun nativeProcessWidgetBlePacket(
        filesDir: String,
        mac: String,
        dataHex: String,
        timeMs: Long
    ): String

    private external fun nativeFlushWidgetAssembler(
        filesDir: String,
        nowMs: Long
    ): String

    private val miBeaconUuid: ParcelUuid =
        ParcelUuid.fromString("0000fe95-0000-1000-8000-00805f9b34fb")

    private val worker = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    private var scanningBle = false
    private var tickRunnable: Runnable? = null

    private val scanCallback = object : ScanCallback() {
        override fun onScanResult(callbackType: Int, result: ScanResult) {
            enqueueResult(result)
        }

        override fun onBatchScanResults(results: MutableList<ScanResult>) {
            for (r in results) {
                enqueueResult(r)
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopScanAndSelf(preserveSaved = false, errorMsg = null)
            }
            ACTION_START, null -> {
                startScanFlow()
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        stopBleInternal()
        cancelTicker()
        worker.shutdownNow()
        super.onDestroy()
    }

    private fun startScanFlow() {
        ensureNotificationChannel()

        if (!hasBlePermission()) {
            status = Status.ERROR
            detailText = "Grant Bluetooth permission"
            WidgetUpdater.updateAll(this)
            stopSelf()
            return
        }

        val startedFg = try {
            val notif = buildNotification("Listening for Xiaomi S400…")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(
                    NOTIF_ID,
                    notif,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
                )
            } else {
                startForeground(NOTIF_ID, notif)
            }
            true
        } catch (t: Throwable) {
            status = Status.ERROR
            detailText = t.message?.take(36) ?: "Permission required"
            WidgetUpdater.updateAll(this)
            stopSelf()
            false
        }
        if (!startedFg) return

        val bm = getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
        val adapter = bm?.adapter
        val scanner = adapter?.bluetoothLeScanner
        if (adapter == null || !adapter.isEnabled || scanner == null) {
            stopScanAndSelf(preserveSaved = false, errorMsg = "Enable Bluetooth on phone")
            return
        }

        status = Status.LISTENING
        liveWeightKg = null
        summaryText = ""
        detailText = ""
        secondsLeft = TIMEOUT_SEC

        try {
            nativeResetWidgetAssembler()
        } catch (t: Throwable) {
            stopScanAndSelf(preserveSaved = false, errorMsg = "Native BLE bridge error")
            return
        }

        val filter = ScanFilter.Builder()
            .setServiceData(miBeaconUuid, byteArrayOf(), byteArrayOf())
            .build()
        val settings = ScanSettings.Builder()
            .setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY)
            .build()

        try {
            @SuppressLint("MissingPermission")
            fun begin() {
                scanner.startScan(listOf(filter), settings, scanCallback)
                scanningBle = true
            }
            begin()
        } catch (t: Throwable) {
            stopScanAndSelf(preserveSaved = false, errorMsg = "BLE scan failed")
            return
        }

        WidgetUpdater.updateAll(this)
        startCountdownTicker()
    }

    private fun startCountdownTicker() {
        cancelTicker()
        val r = object : Runnable {
            override fun run() {
                if (!isActive()) return
                secondsLeft -= 1
                if (secondsLeft <= 0) {
                    worker.execute {
                        val flushRes = try {
                            nativeFlushWidgetAssembler(
                                filesDir.absolutePath,
                                System.currentTimeMillis()
                            )
                        } catch (_: Throwable) {
                            """{"state":"idle"}"""
                        }
                        mainHandler.post {
                            handleRustJson(flushRes, forceFinishOnIdle = true)
                        }
                    }
                    return
                }
                if (status == Status.LOCKED && secondsLeft % 2 == 0) {
                    worker.execute {
                        val flushRes = try {
                            nativeFlushWidgetAssembler(
                                filesDir.absolutePath,
                                System.currentTimeMillis()
                            )
                        } catch (_: Throwable) {
                            """{"state":"idle"}"""
                        }
                        mainHandler.post {
                            handleRustJson(flushRes, forceFinishOnIdle = false)
                        }
                    }
                }
                if (secondsLeft % 3 == 0) {
                    WidgetUpdater.updateAll(this@ScaleScanService)
                }
                mainHandler.postDelayed(this, 1000L)
            }
        }
        tickRunnable = r
        mainHandler.postDelayed(r, 1000L)
    }

    private fun cancelTicker() {
        tickRunnable?.let { mainHandler.removeCallbacks(it) }
        tickRunnable = null
    }

    private fun enqueueResult(result: ScanResult) {
        if (!isActive()) return
        val record = result.scanRecord ?: return
        val serviceData = record.getServiceData(miBeaconUuid) ?: return
        val hex = serviceData.joinToString("") { "%02x".format(it) }
        val mac = result.device?.address ?: "00:00:00:00:00:00"
        val nowMs = System.currentTimeMillis()

        worker.execute {
            if (!isActive()) return@execute
            val json = try {
                nativeProcessWidgetBlePacket(filesDir.absolutePath, mac, hex, nowMs)
            } catch (t: Throwable) {
                JSONObject().put("state", "error").put("message", t.message ?: "JNI error").toString()
            }
            mainHandler.post {
                handleRustJson(json, forceFinishOnIdle = false)
            }
        }
    }

    private fun handleRustJson(rawJson: String, forceFinishOnIdle: Boolean) {
        val obj = try {
            JSONObject(rawJson)
        } catch (_: Throwable) {
            if (forceFinishOnIdle) stopScanAndSelf(preserveSaved = false, errorMsg = null)
            return
        }

        when (obj.optString("state")) {
            "pending" -> {
                val w = obj.optDouble("weight_kg", 0.0)
                val changed = status != Status.LOCKED || liveWeightKg != w
                status = Status.LOCKED
                if (w > 0.0) liveWeightKg = w
                if (changed) {
                    val notifTxt = if (w > 0.0) {
                        String.format(Locale.US, "Weight locked: %.1f kg — keep barefoot…", w)
                    } else {
                        "Weight locked — keep barefoot for impedance…"
                    }
                    updateNotification(notifTxt)
                    WidgetUpdater.updateAll(this)
                }
            }
            "saved" -> {
                val w = obj.optDouble("weight_kg", 0.0)
                if (w > 0.0) liveWeightKg = w
                val bf = if (!obj.isNull("body_fat_pct")) obj.optDouble("body_fat_pct", -1.0) else -1.0
                val mus = if (!obj.isNull("muscle_mass_kg")) obj.optDouble("muscle_mass_kg", -1.0) else -1.0
                val bmi = obj.optDouble("bmi", -1.0)
                summaryText = when {
                    bf > 0.0 && mus > 0.0 ->
                        String.format(Locale.US, "Saved • %.1f%% fat • %.1f kg", bf, mus)
                    bf > 0.0 ->
                        String.format(Locale.US, "Saved • %.1f%% fat", bf)
                    bmi > 0.0 ->
                        String.format(Locale.US, "Saved • BMI %.1f", bmi)
                    else -> "Weigh-in saved"
                }
                lastSavedAtMs = System.currentTimeMillis()
                stopScanAndSelf(preserveSaved = true, errorMsg = null)
            }
            "error" -> {
                val msg = obj.optString("message", "Check bindkey in Settings")
                stopScanAndSelf(preserveSaved = false, errorMsg = msg)
            }
            else -> {
                if (forceFinishOnIdle) {
                    stopScanAndSelf(preserveSaved = false, errorMsg = null)
                }
            }
        }
    }

    private fun stopScanAndSelf(preserveSaved: Boolean, errorMsg: String?) {
        cancelTicker()
        stopBleInternal()
        when {
            errorMsg != null -> {
                status = Status.ERROR
                detailText = errorMsg
            }
            preserveSaved -> {
                status = Status.SAVED
            }
            else -> {
                status = Status.IDLE
                liveWeightKg = null
                detailText = ""
            }
        }
        WidgetUpdater.updateAll(this)
        try {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (_: Throwable) {
        }
        stopSelf()
    }

    @SuppressLint("MissingPermission")
    private fun stopBleInternal() {
        if (!scanningBle) return
        val bm = getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
        val scanner = bm?.adapter?.bluetoothLeScanner
        try {
            scanner?.stopScan(scanCallback)
        } catch (_: Throwable) {
        }
        scanningBle = false
    }

    private fun hasBlePermission(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.BLUETOOTH_SCAN
            ) == PackageManager.PERMISSION_GRANTED
        } else {
            ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.ACCESS_FINE_LOCATION
            ) == PackageManager.PERMISSION_GRANTED
        }
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                val ch = NotificationChannel(
                    CHANNEL_ID,
                    "Xiaomi S400 Live Weigh-in",
                    NotificationManager.IMPORTANCE_LOW
                ).apply {
                    description = "Active BLE scanning triggered from the S400 Home Screen Widget"
                    setShowBadge(false)
                }
                nm.createNotificationChannel(ch)
            }
        }
    }

    private fun buildNotification(content: String): Notification {
        val stopIntent = Intent(this, ScaleScanService::class.java).apply {
            action = ACTION_STOP
        }
        val stopPi = PendingIntent.getService(
            this,
            205,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val openPi = PendingIntent.getActivity(
            this,
            206,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("Xiaomi S400 Scale")
            .setContentText(content)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openPi)
            .addAction(0, "Stop", stopPi)
            .build()
    }

    private fun updateNotification(content: String) {
        try {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            nm.notify(NOTIF_ID, buildNotification(content))
        } catch (_: Throwable) {
        }
    }
}
