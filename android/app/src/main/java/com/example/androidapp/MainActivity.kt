package com.example.androidapp

import android.Manifest
import android.app.NativeActivity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.WindowInsets
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

class MainActivity : NativeActivity() {
    companion object {
        init {
            System.loadLibrary("androidapp")
        }
    }

    private lateinit var bleScanner: BleScaleScanner

    override fun onCreate(savedInstanceState: Bundle?) {
        bleScanner = BleScaleScanner(this)
        super.onCreate(savedInstanceState)
        applySystemBarTheme(readSavedDarkMode())
        HealthHubWidgetProvider.updateAllWidgets(this)
    }

    override fun onResume() {
        super.onResume()
        applySystemBarTheme(readSavedDarkMode())
    }

    override fun onPause() {
        HealthHubWidgetProvider.updateAllWidgets(this)
        super.onPause()
    }

    override fun onDestroy() {
        bleScanner.stopScan()
        HealthHubWidgetProvider.updateAllWidgets(this)
        super.onDestroy()
    }

    private fun readSavedDarkMode(): Boolean {
        return try {
            val file = File(filesDir, "health_hub_store.json")
            if (file.exists()) {
                JSONObject(file.readText())
                    .optJSONObject("settings")
                    ?.optBoolean("dark_mode", true)
                    ?: true
            } else {
                true
            }
        } catch (_: Throwable) {
            true
        }
    }

    fun applySystemBarTheme(isDark: Boolean) {
        runOnUiThread {
            try {
                val controller = WindowCompat.getInsetsController(window, window.decorView)
                controller.isAppearanceLightStatusBars = !isDark
                controller.isAppearanceLightNavigationBars = !isDark
            } catch (_: Throwable) {
            }
        }
    }

    @Suppress("unused")
    fun refreshWidgets() {
        val isDark = readSavedDarkMode()
        applySystemBarTheme(isDark)
        runOnUiThread {
            HealthHubWidgetProvider.updateAllWidgets(this)
        }
    }

    @Suppress("unused")
    fun requestPermissions() {
        runOnUiThread {
            val intent = Intent(this, PermissionsActivity::class.java)
            startActivity(intent)
        }
    }

    @Suppress("unused")
    fun getPermissionsStatusJson(): String {
        val bleGranted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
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
        val hcAvail = HealthBridge.isAvailable(this)
        val hcGranted = HealthBridge.hasPermissions(this)
        return JSONObject().apply {
            put("health_granted", hcGranted)
            put("ble_granted", bleGranted)
            put("hc_available", hcAvail)
        }.toString()
    }

    @Suppress("unused")
    fun getSafeInsetsJson(): String {
        val density = resources.displayMetrics.density.coerceAtLeast(1f)
        var topDp = 42f
        var bottomDp = 18f
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val insets = window?.decorView?.rootWindowInsets?.getInsetsIgnoringVisibility(
                WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
            )
            if (insets != null) {
                topDp = (insets.top / density).coerceAtLeast(42f)
                bottomDp = (insets.bottom / density).coerceAtLeast(18f)
            }
        }
        return JSONObject().apply {
            put("top_dp", topDp.toDouble())
            put("bottom_dp", bottomDp.toDouble())
        }.toString()
    }

    @Suppress("unused")
    fun getClipboardText(): String {
        val ref = AtomicReference("")
        val latch = CountDownLatch(1)
        runOnUiThread {
            try {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                val item = cm?.primaryClip?.getItemAt(0)
                val text = item?.coerceToText(this)?.toString() ?: ""
                ref.set(text)
            } catch (_: Throwable) {
            } finally {
                latch.countDown()
            }
        }
        latch.await(1500, TimeUnit.MILLISECONDS)
        return ref.get()
    }

    @Suppress("unused")
    fun setClipboardText(text: String) {
        runOnUiThread {
            try {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                cm?.setPrimaryClip(ClipData.newPlainText("Health Hub", text))
            } catch (_: Throwable) {
            }
        }
    }

    @Suppress("unused")
    fun readHealthJson(startMs: Long, endMs: Long): String {
        return HealthBridge.readAllJson(this, startMs, endMs)
    }

    @Suppress("unused")
    fun startScaleScan() {
        bleScanner.startScan()
    }

    @Suppress("unused")
    fun stopScaleScan() {
        bleScanner.stopScan()
    }

    @Suppress("unused")
    fun pollBleEventsJson(): String {
        return bleScanner.pollEventsJson()
    }

    @Suppress("unused")
    fun fetchLatestReleaseJson(): String {
        var conn: HttpURLConnection? = null
        return try {
            val url = URL("https://api.github.com/repos/carlesaguilarr/Health-hub/releases/latest")
            conn = (url.openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                instanceFollowRedirects = true
                connectTimeout = 8000
                readTimeout = 8000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "HealthHub-Android")
            }
            val code = conn.responseCode
            if (code in 200..299) {
                conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
            } else if (code == 404) {
                """{"__status":404}"""
            } else {
                val errBody = conn.errorStream
                    ?.bufferedReader(Charsets.UTF_8)
                    ?.use { it.readText() }
                    ?.take(160)
                    ?: ""
                JSONObject()
                    .put("__error", "GitHub HTTP $code${if (errBody.isNotEmpty()) ": $errBody" else ""}")
                    .toString()
            }
        } catch (t: Throwable) {
            JSONObject().put("__error", t.message ?: t.javaClass.simpleName).toString()
        } finally {
            conn?.disconnect()
        }
    }

    @Suppress("unused")
    fun exportJsonFile(fileName: String, jsonContent: String): String {
        val safeName = File(fileName).name.ifBlank { "health_hub_export.json" }
        val result = AtomicReference("OK")
        val latch = CountDownLatch(1)
        try {
            val exportDir = File(cacheDir, "exports")
            if (!exportDir.exists() && !exportDir.mkdirs()) {
                return "ERROR: Could not create exports cache directory"
            }
            exportDir.listFiles()
                ?.filter { it.isFile && it.name.startsWith("health_hub_export_") && it.name.endsWith(".json") }
                ?.forEach { it.delete() }

            val outFile = File(exportDir, safeName)
            outFile.writeText(jsonContent, Charsets.UTF_8)

            val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", outFile)
            runOnUiThread {
                try {
                    val sendIntent = Intent(Intent.ACTION_SEND).apply {
                        type = "application/json"
                        putExtra(Intent.EXTRA_STREAM, uri)
                        putExtra(Intent.EXTRA_SUBJECT, safeName)
                        clipData = ClipData.newRawUri(safeName, uri)
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    }
                    startActivity(Intent.createChooser(sendIntent, "Export Health Hub JSON"))
                } catch (t: Throwable) {
                    result.set("ERROR: ${t.message ?: t.javaClass.simpleName}")
                } finally {
                    latch.countDown()
                }
            }
            if (!latch.await(3000, TimeUnit.MILLISECONDS)) {
                return "ERROR: Timed out opening share sheet"
            }
            return result.get()
        } catch (t: Throwable) {
            return "ERROR: ${t.message ?: t.javaClass.simpleName}"
        }
    }

    @Suppress("unused")
    fun openUrl(url: String) {
        if (!url.startsWith("https://")) return
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
                startActivity(intent)
            } catch (_: Throwable) {
            }
        }
    }
}
