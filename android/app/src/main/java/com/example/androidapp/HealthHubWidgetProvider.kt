package com.example.androidapp

import android.Manifest
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.os.Build
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.view.View
import android.widget.RemoteViews
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.io.File
import java.text.NumberFormat
import java.time.LocalDate
import java.util.Locale
import kotlin.math.max
import kotlin.math.min

/**
 * Widget 1 (4x2): Last Day Steps & Heart (Google Fitbit Air)
 */
class HealthHubWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray
    ) {
        for (id in appWidgetIds) {
            WidgetUpdater.updateActivityWidget(context, appWidgetManager, id)
        }
    }

    companion object {
        fun updateAllWidgets(context: Context) {
            WidgetUpdater.updateAll(context)
        }
    }
}

/**
 * Widget 2 (4x2): Last Sleep (Google Fitbit Air)
 */
class SleepWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray
    ) {
        for (id in appWidgetIds) {
            WidgetUpdater.updateSleepWidget(context, appWidgetManager, id)
        }
    }
}

/**
 * Widget 3 (4x2): Last Weigh-in (Xiaomi Scale S400)
 */
class ScaleWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray
    ) {
        for (id in appWidgetIds) {
            WidgetUpdater.updateScaleWidget(context, appWidgetManager, id)
        }
    }
}

internal data class WidgetPalette(
    val bg: Int,
    val divider: Int,
    val inkStrong: Int,
    val inkMid: Int,
    val inkMuted: Int,
    val track: Int,
    val red: Int,
) {
    companion object {
        fun sumi(): WidgetPalette = WidgetPalette(
            bg = Color.parseColor("#171614"),
            divider = Color.parseColor("#24211E"),
            inkStrong = Color.parseColor("#F2EFE9"),
            inkMid = Color.parseColor("#B5AFA6"),
            inkMuted = Color.parseColor("#847E76"),
            track = Color.parseColor("#45413C"),
            red = Color.parseColor("#DC3E35"),
        )

        fun washi(): WidgetPalette = WidgetPalette(
            bg = Color.parseColor("#FAF8F3"),
            divider = Color.parseColor("#E3DDD3"),
            inkStrong = Color.parseColor("#1A1917"),
            inkMid = Color.parseColor("#4C4842"),
            inkMuted = Color.parseColor("#746E66"),
            track = Color.parseColor("#D6D0C5"),
            red = Color.parseColor("#C63028"),
        )
    }
}

internal object WidgetUpdater {
    private const val BAR_W = 360
    private const val BAR_H = 36

    fun updateAll(context: Context) {
        try {
            val mgr = AppWidgetManager.getInstance(context)
            mgr.getAppWidgetIds(ComponentName(context, HealthHubWidgetProvider::class.java))
                ?.forEach { updateActivityWidget(context, mgr, it) }
            mgr.getAppWidgetIds(ComponentName(context, SleepWidgetProvider::class.java))
                ?.forEach { updateSleepWidget(context, mgr, it) }
            mgr.getAppWidgetIds(ComponentName(context, ScaleWidgetProvider::class.java))
                ?.forEach { updateScaleWidget(context, mgr, it) }
            mgr.getAppWidgetIds(ComponentName(context, ScaleScanWidgetProvider::class.java))
                ?.forEach { updateScaleScanWidget(context, mgr, it) }
        } catch (_: Throwable) {
        }
    }

    private fun attachLaunchIntent(context: Context, views: RemoteViews, targetId: Int, requestCode: Int) {
        val launchIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pi = PendingIntent.getActivity(
            context,
            requestCode,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        views.setOnClickPendingIntent(targetId, pi)
    }

    private fun hasBlePermission(context: Context): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.BLUETOOTH_SCAN
            ) == PackageManager.PERMISSION_GRANTED
        } else {
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.ACCESS_FINE_LOCATION
            ) == PackageManager.PERMISSION_GRANTED
        }
    }

    private fun loadStore(context: Context): JSONObject? {
        return try {
            val file = File(context.filesDir, "health_hub_store.json")
            if (file.exists()) JSONObject(file.readText()) else null
        } catch (_: Throwable) {
            null
        }
    }

    private fun paletteFor(root: JSONObject?): Pair<WidgetPalette, Boolean> {
        val isDark = root?.optJSONObject("settings")?.optBoolean("dark_mode", true) ?: true
        val pal = if (isDark) WidgetPalette.sumi() else WidgetPalette.washi()
        return Pair(pal, isDark)
    }

    private fun applyDualWidgetTheme(views: RemoteViews, pal: WidgetPalette, isDark: Boolean) {
        views.setInt(
            R.id.widget_root,
            "setBackgroundResource",
            if (isDark) R.drawable.widget_bg else R.drawable.widget_bg_washi
        )
        views.setInt(R.id.widget_divider, "setBackgroundColor", pal.divider)
        views.setTextColor(R.id.widget_left_label, pal.inkMuted)
        views.setTextColor(R.id.widget_right_label, pal.inkMuted)
        views.setTextColor(R.id.widget_left_badge, pal.red)
        views.setTextColor(R.id.widget_right_badge, pal.red)
        views.setTextColor(R.id.widget_left_main, pal.inkStrong)
        views.setTextColor(R.id.widget_right_main, pal.inkStrong)
        views.setTextColor(R.id.widget_left_sub, pal.inkMuted)
        views.setTextColor(R.id.widget_right_sub, pal.inkMuted)
    }

    private fun formatValueWithUnit(value: String, unit: String, unitColor: Int): CharSequence {
        val full = "$value $unit"
        val ss = SpannableString(full)
        val start = value.length
        ss.setSpan(RelativeSizeSpan(0.52f), start, full.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        ss.setSpan(ForegroundColorSpan(unitColor), start, full.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        return ss
    }

    private fun setBadge(views: RemoteViews, viewId: Int, text: String, color: Int) {
        if (text.isBlank()) {
            views.setViewVisibility(viewId, View.GONE)
        } else {
            views.setViewVisibility(viewId, View.VISIBLE)
            views.setTextViewText(viewId, text)
            views.setTextColor(viewId, color)
        }
    }

    private fun piecewise4ZoneNorm(
        value: Float,
        b1: Float,
        b2: Float,
        b3: Float,
        loFloor: Float,
        hiCeil: Float
    ): Float {
        return when {
            value < b1 -> ((value - loFloor) / max(0.1f, b1 - loFloor)).coerceIn(0.05f, 0.98f) * 0.25f
            value < b2 -> 0.25f + ((value - b1) / max(0.1f, b2 - b1)).coerceIn(0.02f, 0.98f) * 0.25f
            value < b3 -> 0.50f + ((value - b2) / max(0.1f, b3 - b2)).coerceIn(0.02f, 0.98f) * 0.25f
            else -> 0.75f + ((value - b3) / max(0.1f, hiCeil - b3)).coerceIn(0.02f, 0.95f) * 0.25f
        }
    }

    private data class ScaleSummary(
        val weightKg: Float,
        val deltaKg: Float?,
        val bmi: Float,
        val bmiNorm: Float,
        val bodyFatPct: Float?,
        val bodyFatNorm: Float?,
        val muscleKg: Float?,
        val fatMassKg: Float?,
        val boneKg: Float?,
        val waterPct: Float?,
        val visceral: Float?,
    )

    private fun computeLatestScaleSummary(root: JSONObject?): ScaleSummary? {
        val scaleArr = root?.optJSONArray("scale") ?: return null
        if (scaleArr.length() == 0) return null
        val mObj = scaleArr.optJSONObject(scaleArr.length() - 1) ?: return null
        val prevObj = if (scaleArr.length() >= 2) scaleArr.optJSONObject(scaleArr.length() - 2) else null

        val w = mObj.optDouble("weight_kg", 0.0).toFloat()
        if (w <= 0f) return null
        val delta = prevObj?.let {
            val pw = it.optDouble("weight_kg", 0.0).toFloat()
            if (pw > 0f) w - pw else null
        }

        val profile = root.optJSONObject("profile")
        val heightCm = profile?.optDouble("height_cm", 175.0)?.toFloat() ?: 175.0f
        val birthYear = profile?.optInt("birth_year", 1990) ?: 1990
        val male = (profile?.optString("sex", "Male") ?: "Male") == "Male"
        val age = max(10, LocalDate.now().year - birthYear).toFloat()
        val hM = heightCm / 100f
        val bmi = w / (hM * hM)
        val bmiNorm = piecewise4ZoneNorm(bmi, 18.5f, 25.0f, 30.0f, 14.0f, 40.0f)

        val z1 = if (!mObj.isNull("impedance_low")) mObj.optDouble("impedance_low", 0.0).toFloat() else 0f
        val z2 = if (!mObj.isNull("impedance_high")) mObj.optDouble("impedance_high", 0.0).toFloat() else 0f
        val valid1 = z1 in 100f..3000f
        val valid2 = z2 in 100f..3000f

        if (!valid1 && !valid2) {
            return ScaleSummary(w, delta, bmi, bmiNorm, null, null, null, null, null, null, null)
        }

        val isDual = valid1 && valid2
        val zLf = if (isDual) max(z1, z2) else if (valid1) z1 else z2
        val zHf = if (isDual) min(z1, z2) else 0f
        val zEff = if (isDual) 0.70f * zLf + 0.30f * zHf else zLf

        var lbm = (heightCm * 9.058f / 100f) * (heightCm / 100f) +
            w * 0.32f + 12.226f - zEff * 0.0068f - age * 0.0542f
        if (!male && isDual) {
            lbm *= 0.84f
        }
        lbm = min(lbm, w * 0.98f)

        val bf = if (isDual) {
            (((w - lbm) / w) * 100f).coerceIn(if (male) 5f else 10f, 75f)
        } else {
            val sub = if (!male && age <= 49f) 9.25f else if (!male) 7.25f else 0.8f
            ((1f - ((lbm - sub) / w)) * 100f).coerceIn(3f, 75f)
        }

        val fatMass = w * (bf / 100f)
        val baseBone = if (male) 0.18016894f else 0.245691014f
        var bone = (baseBone - lbm * 0.05158f) * -1f
        bone += if (bone > 2.2f) 0.1f else -0.1f
        bone = bone.coerceIn(0.5f, 8.0f)
        val muscle = max(0f, (w - fatMass) - bone)
        val water = if (isDual) {
            ((100f - bf) * 0.73f).coerceIn(35f, 75f)
        } else {
            val w0 = (100f - bf) * 0.7f
            (w0 * if (w0 <= 50f) 1.02f else 0.98f).coerceIn(35f, 75f)
        }
        val vf = if (isDual) {
            val fmi = fatMass / (hM * hM)
            (if (male) fmi + age * 0.05f else fmi * 0.85f + age * 0.05f).coerceIn(1f, 50f)
        } else {
            val sub = (heightCm * 0.0826f * heightCm) - (heightCm * 0.4f)
            (((w * 305f) / (sub + 48f)) - 2.9f + age * 0.15f).coerceIn(1f, 50f)
        }

        val (bfLo, bfHi, bfObese) = when {
            male && age < 40f -> Triple(8f, 20f, 25f)
            male && age < 60f -> Triple(11f, 22f, 28f)
            male -> Triple(13f, 25f, 30f)
            !male && age < 40f -> Triple(21f, 33f, 39f)
            !male && age < 60f -> Triple(23f, 34f, 40f)
            else -> Triple(24f, 36f, 42f)
        }
        val bfNorm = piecewise4ZoneNorm(bf, bfLo, bfHi, bfObese, 4f, bfObese + 12f)

        return ScaleSummary(w, delta, bmi, bmiNorm, bf, bfNorm, muscle, fatMass, bone, water, vf)
    }

    // -----------------------------------------------------------------------
    // 1. Last Day Steps & Heart 4x2 Widget (Wabi-Sabi Concept 1:1)
    // -----------------------------------------------------------------------
    fun updateActivityWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val views = RemoteViews(context.packageName, R.layout.widget_health_hub)
        attachLaunchIntent(context, views, R.id.widget_root, 101)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        applyDualWidgetTheme(views, pal, isDark)

        views.setTextViewText(R.id.widget_left_label, "STEPS")
        views.setTextViewText(R.id.widget_right_label, "RESTING HR")

        val daysObj = root?.optJSONObject("days")
        if (daysObj == null) {
            setBadge(views, R.id.widget_left_badge, "0%", pal.red)
            setBadge(views, R.id.widget_right_badge, "●", pal.red)
            views.setTextViewText(R.id.widget_left_main, "0")
            views.setTextViewText(R.id.widget_left_sub, "0.0 km • 0 kcal")
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "bpm", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "HRV – • Ex 0m")
            views.setImageViewBitmap(R.id.widget_left_chart, drawWabiProgressBar(0f, pal, false))
            views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(0f, pal))
            mgr.updateAppWidget(widgetId, views)
            return
        }

        val nf = NumberFormat.getIntegerInstance(Locale.US)
        val keys = daysObj.keys().asSequence().toList().sorted()
        val bestKey = keys.lastOrNull { k ->
            val d = daysObj.optJSONObject(k)
            d != null && (!d.isNull("steps") || !d.isNull("resting_hr") || !d.isNull("hrv_rmssd"))
        } ?: keys.lastOrNull()

        var stepsRatio = 0f
        var rhrNorm = 0f

        if (bestKey == null) {
            setBadge(views, R.id.widget_left_badge, "0%", pal.red)
            setBadge(views, R.id.widget_right_badge, "●", pal.red)
            views.setTextViewText(R.id.widget_left_main, "0")
            views.setTextViewText(R.id.widget_left_sub, "0.0 km • 0 kcal")
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "bpm", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "HRV – • Ex 0m")
        } else {
            val d = daysObj.optJSONObject(bestKey)
            val stepsVal = if (d != null && !d.isNull("steps")) d.optLong("steps", 0L) else 0L
            stepsRatio = (stepsVal.toFloat() / 10000f).coerceIn(0f, 1f)
            val pct = min(999, ((stepsVal.toDouble() / 10000.0) * 100.0).toInt())

            val distKm = if (d != null && !d.isNull("distance_m")) {
                String.format(Locale.US, "%.1f km", d.optDouble("distance_m", 0.0) / 1000.0)
            } else "0.0 km"

            val kcal = if (d != null && !d.isNull("active_kcal")) {
                String.format(Locale.US, "%.0f kcal", d.optDouble("active_kcal", 0.0))
            } else "0 kcal"

            var rhrVal: Double? = null
            var hrvVal: Double? = null
            for (k in keys.asReversed()) {
                val dayItem = daysObj.optJSONObject(k) ?: continue
                if (rhrVal == null && !dayItem.isNull("resting_hr")) {
                    val v = dayItem.optDouble("resting_hr", 0.0)
                    if (v > 0) rhrVal = v
                }
                if (hrvVal == null && !dayItem.isNull("hrv_rmssd")) {
                    val v = dayItem.optDouble("hrv_rmssd", 0.0)
                    if (v > 0) hrvVal = v
                }
                if (rhrVal != null && hrvVal != null) break
            }

            if (rhrVal != null) {
                rhrNorm = piecewise4ZoneNorm(rhrVal.toFloat(), 50f, 70f, 85f, 38f, 105f)
            }

            val rhrNum = rhrVal?.let { String.format(Locale.US, "%.0f", it) } ?: "–"
            val hrvStr = hrvVal?.let { String.format(Locale.US, "HRV %.0f ms", it) } ?: "HRV –"
            val exStr = if (d != null && !d.isNull("exercise_min")) {
                String.format(Locale.US, "Ex %.0fm", d.optDouble("exercise_min", 0.0))
            } else "Ex 0m"

            setBadge(views, R.id.widget_left_badge, "$pct%", pal.red)
            setBadge(views, R.id.widget_right_badge, "●", pal.red)
            views.setTextViewText(R.id.widget_left_main, nf.format(stepsVal))
            views.setTextViewText(R.id.widget_left_sub, "$distKm • $kcal")
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit(rhrNum, "bpm", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "$hrvStr • $exStr")
        }

        views.setImageViewBitmap(R.id.widget_left_chart, drawWabiProgressBar(stepsRatio, pal, true))
        views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(rhrNorm, pal))
        mgr.updateAppWidget(widgetId, views)
    }

    // -----------------------------------------------------------------------
    // 2. Last Sleep 4x2 Widget (Wabi-Sabi Concept 1:1)
    // -----------------------------------------------------------------------
    fun updateSleepWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val views = RemoteViews(context.packageName, R.layout.widget_health_hub)
        attachLaunchIntent(context, views, R.id.widget_root, 102)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        applyDualWidgetTheme(views, pal, isDark)

        views.setTextViewText(R.id.widget_left_label, "LAST SLEEP")
        views.setTextViewText(R.id.widget_right_label, "STAGES")
        setBadge(views, R.id.widget_left_badge, "", pal.red)

        val sleepArr = root?.optJSONArray("sleep")
        if (sleepArr == null || sleepArr.length() == 0) {
            setBadge(views, R.id.widget_right_badge, "REM –", pal.red)
            views.setTextViewText(R.id.widget_left_main, "–h –m")
            views.setTextViewText(R.id.widget_left_sub, "Bed – • Ef. –")
            views.setTextViewText(R.id.widget_right_main, "Deep –")
            views.setTextViewText(R.id.widget_right_sub, "REM – • Light –")
            views.setImageViewBitmap(R.id.widget_left_chart, drawWabiProgressBar(0f, pal, false))
            views.setImageViewBitmap(R.id.widget_right_chart, drawWabiSleepStages(0f, 0f, 0f, 0f, pal))
            mgr.updateAppWidget(widgetId, views)
            return
        }

        val sObj = sleepArr.optJSONObject(sleepArr.length() - 1)
        if (sObj != null) {
            val startMs = sObj.optLong("start_ms", 0L)
            val endMs = sObj.optLong("end_ms", 0L)
            val inBedMin = max(0.0, (endMs - startMs) / 60000.0)
            val bedMin = sObj.optInt("bedtime_min", 0).let { ((it % 1440) + 1440) % 1440 }
            val bedClock = String.format(Locale.US, "%02d:%02d", bedMin / 60, bedMin % 60)

            var deepMin = 0.0
            var remMin = 0.0
            var lightMin = 0.0
            var sleepingMin = 0.0
            var awakeMin = 0.0
            val stages = sObj.optJSONArray("stages")
            if (stages != null && stages.length() > 0) {
                for (i in 0 until stages.length()) {
                    val st = stages.optJSONObject(i) ?: continue
                    val dur = max(0.0, (st.optLong("end_ms", 0L) - st.optLong("start_ms", 0L)) / 60000.0)
                    when (st.optString("kind")) {
                        "Deep" -> deepMin += dur
                        "Rem" -> remMin += dur
                        "Light" -> lightMin += dur
                        "Sleeping" -> sleepingMin += dur
                        "Awake", "AwakeInBed", "OutOfBed" -> awakeMin += dur
                        else -> {}
                    }
                }
            } else {
                lightMin = inBedMin
            }

            val asleepMin = if (stages != null && stages.length() > 0) {
                deepMin + remMin + lightMin + sleepingMin
            } else {
                inBedMin
            }
            val effPct = if (inBedMin > 1.0) ((asleepMin / inBedMin) * 100.0).coerceIn(0.0, 100.0) else 100.0
            val remPct = if (asleepMin > 1.0) ((remMin / asleepMin) * 100.0).coerceIn(0.0, 100.0) else 0.0

            val asleepStr = String.format(
                Locale.US,
                "%dh %02dm",
                asleepMin.toInt() / 60,
                asleepMin.toInt() % 60
            )
            val deepHero = if (deepMin >= 60.0) {
                String.format(Locale.US, "Deep %dh %02dm", deepMin.toInt() / 60, deepMin.toInt() % 60)
            } else {
                String.format(Locale.US, "Deep %.0fm", deepMin)
            }

            val sleepRatio = (asleepMin.toFloat() / 480f).coerceIn(0f, 1f)

            setBadge(views, R.id.widget_right_badge, String.format(Locale.US, "REM %.0f%%", remPct), pal.red)
            views.setTextViewText(R.id.widget_left_main, asleepStr)
            views.setTextViewText(viewsIdOrLeftSub(), String.format(Locale.US, "%s • Ef. %.0f%%", bedClock, effPct))
            views.setTextViewText(R.id.widget_right_main, deepHero)
            views.setTextViewText(
                R.id.widget_right_sub,
                String.format(Locale.US, "REM %.0fm • Light %.0fm", remMin, lightMin)
            )

            views.setImageViewBitmap(
                R.id.widget_left_chart,
                drawWabiProgressBar(sleepRatio, pal, sleepRatio >= 0.88f)
            )
            views.setImageViewBitmap(
                R.id.widget_right_chart,
                drawWabiSleepStages(
                    deepMin.toFloat(),
                    remMin.toFloat(),
                    lightMin.toFloat(),
                    awakeMin.toFloat(),
                    pal
                )
            )
        }

        mgr.updateAppWidget(widgetId, views)
    }

    private fun viewsIdOrLeftSub(): Int = R.id.widget_left_sub

    // -----------------------------------------------------------------------
    // 3. Last Weigh-in (Xiaomi Scale S400) 4x2 Widget (Wabi-Sabi Concept 1:1)
    // -----------------------------------------------------------------------
    fun updateScaleWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val views = RemoteViews(context.packageName, R.layout.widget_health_hub)
        attachLaunchIntent(context, views, R.id.widget_root, 103)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        applyDualWidgetTheme(views, pal, isDark)

        views.setTextViewText(R.id.widget_left_label, "XIAOMI S400")
        views.setTextViewText(R.id.widget_right_label, "FAT / MUSCLE")
        setBadge(views, R.id.widget_right_badge, "", pal.red)

        val summary = computeLatestScaleSummary(root)
        if (summary == null) {
            setBadge(views, R.id.widget_left_badge, "", pal.red)
            views.setTextViewText(R.id.widget_left_main, formatValueWithUnit("–", "kg", pal.inkMuted))
            views.setTextViewText(R.id.widget_left_sub, "BMI – • Visc –")
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "%", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "Step barefoot for BIA")
            views.setImageViewBitmap(R.id.widget_left_chart, drawWabiPrecisionLine(0f, pal))
            views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(0f, pal))
            mgr.updateAppWidget(widgetId, views)
            return
        }

        val deltaStr = summary.deltaKg?.let { String.format(Locale.US, "%+.1f kg", it) } ?: ""
        setBadge(views, R.id.widget_left_badge, deltaStr, pal.red)

        val wStr = String.format(Locale.US, "%.1f", summary.weightKg)
        views.setTextViewText(R.id.widget_left_main, formatValueWithUnit(wStr, "kg", pal.inkMuted))

        if (summary.bodyFatPct != null && summary.muscleKg != null && summary.fatMassKg != null && summary.boneKg != null) {
            val viscStr = summary.visceral?.let { String.format(Locale.US, "Visc %.0f", it) } ?: "Visc –"
            views.setTextViewText(
                R.id.widget_left_sub,
                String.format(Locale.US, "BMI %.1f • %s", summary.bmi, viscStr)
            )
            val bfStr = String.format(Locale.US, "%.1f", summary.bodyFatPct)
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit(bfStr, "%", pal.inkMuted))
            views.setTextViewText(
                R.id.widget_right_sub,
                String.format(Locale.US, "%.1f kg muscle", summary.muscleKg)
            )
            views.setImageViewBitmap(
                R.id.widget_left_chart,
                drawWabiCompositionStrip(summary.muscleKg, summary.fatMassKg, summary.boneKg, pal)
            )
            views.setImageViewBitmap(
                R.id.widget_right_chart,
                drawWabiPrecisionLine(summary.bodyFatNorm ?: 0f, pal)
            )
        } else {
            views.setTextViewText(
                R.id.widget_left_sub,
                String.format(Locale.US, "BMI %.1f", summary.bmi)
            )
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "%", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "Step barefoot for BIA")
            views.setImageViewBitmap(R.id.widget_left_chart, drawWabiPrecisionLine(summary.bmiNorm, pal))
            views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(0f, pal))
        }

        mgr.updateAppWidget(widgetId, views)
    }

    // -----------------------------------------------------------------------
    // 4. Interactive S400 Live Weigh-in 4x2 Widget (Start / Stop BLE from Home)
    // -----------------------------------------------------------------------
    fun updateScaleScanWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val views = RemoteViews(context.packageName, R.layout.widget_scale_scan)
        attachLaunchIntent(context, views, R.id.widget_scan_info_area, 200)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        val summary = computeLatestScaleSummary(root)

        views.setInt(
            R.id.widget_scan_root,
            "setBackgroundResource",
            if (isDark) R.drawable.widget_bg else R.drawable.widget_bg_washi
        )
        views.setInt(R.id.widget_scan_divider, "setBackgroundColor", pal.divider)
        views.setTextColor(R.id.widget_scan_label, pal.inkMuted)
        views.setTextColor(R.id.widget_scan_main, pal.inkStrong)
        views.setTextColor(R.id.widget_scan_sub, pal.inkMuted)
        views.setTextColor(R.id.widget_scan_hint, pal.inkMuted)
        views.setTextViewText(R.id.widget_scan_label, "S400 LIVE")

        val active = ScaleScanService.isActive()
        val recentSaved = ScaleScanService.status == ScaleScanService.Status.SAVED &&
            (System.currentTimeMillis() - ScaleScanService.lastSavedAtMs) < 300_000L

        when {
            ScaleScanService.status == ScaleScanService.Status.LISTENING -> {
                setBadge(views, R.id.widget_scan_badge, "LISTENING", pal.red)
                views.setTextViewText(R.id.widget_scan_main, "Listening…")
                views.setTextViewText(R.id.widget_scan_sub, "Step on S400 barefoot")
                views.setImageViewBitmap(R.id.widget_scan_chart, drawScanPulseLine(0.35f, pal))
                views.setTextViewText(R.id.widget_scan_hint, "${ScaleScanService.secondsLeft}s remaining")
            }
            ScaleScanService.status == ScaleScanService.Status.LOCKED -> {
                setBadge(views, R.id.widget_scan_badge, "LOCKED", pal.red)
                val w = ScaleScanService.liveWeightKg
                if (w != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(String.format(Locale.US, "%.1f", w), "kg", pal.inkMuted)
                    )
                } else {
                    views.setTextViewText(R.id.widget_scan_main, "Measuring…")
                }
                views.setTextViewText(R.id.widget_scan_sub, "Keep standing for BIA…")
                views.setImageViewBitmap(R.id.widget_scan_chart, drawScanPulseLine(0.72f, pal))
                views.setTextViewText(R.id.widget_scan_hint, "Reading impedance • ${ScaleScanService.secondsLeft}s")
            }
            recentSaved -> {
                setBadge(views, R.id.widget_scan_badge, "SAVED", pal.red)
                val w = ScaleScanService.liveWeightKg ?: summary?.weightKg?.toDouble()
                if (w != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(String.format(Locale.US, "%.1f", w), "kg", pal.inkMuted)
                    )
                } else {
                    views.setTextViewText(R.id.widget_scan_main, "Saved")
                }
                val sub = ScaleScanService.summaryText.ifBlank { "Weigh-in saved" }
                views.setTextViewText(R.id.widget_scan_sub, sub)
                views.setImageViewBitmap(
                    R.id.widget_scan_chart,
                    if (summary?.muscleKg != null && summary.fatMassKg != null && summary.boneKg != null) {
                        drawWabiCompositionStrip(summary.muscleKg, summary.fatMassKg, summary.boneKg, pal)
                    } else {
                        drawWabiProgressBar(1f, pal, true)
                    }
                )
                views.setTextViewText(R.id.widget_scan_hint, "Tap Scan for next")
            }
            ScaleScanService.status == ScaleScanService.Status.ERROR -> {
                setBadge(views, R.id.widget_scan_badge, "ERROR", pal.red)
                views.setTextViewText(R.id.widget_scan_main, "Check setup")
                views.setTextViewText(
                    R.id.widget_scan_sub,
                    ScaleScanService.detailText.ifBlank { "Open app Settings" }
                )
                views.setImageViewBitmap(R.id.widget_scan_chart, drawWabiPrecisionLine(0f, pal))
                views.setTextViewText(R.id.widget_scan_hint, "BLE 0xFE95 • 90s")
            }
            else -> {
                setBadge(views, R.id.widget_scan_badge, "READY", pal.inkMuted)
                if (summary != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(
                            String.format(Locale.US, "%.1f", summary.weightKg),
                            "kg",
                            pal.inkMuted
                        )
                    )
                    val bfPart = summary.bodyFatPct?.let { String.format(Locale.US, "Fat %.1f%% • ", it) } ?: ""
                    views.setTextViewText(R.id.widget_scan_sub, "${bfPart}Tap Scan to weigh in")
                    views.setImageViewBitmap(
                        R.id.widget_scan_chart,
                        if (summary.muscleKg != null && summary.fatMassKg != null && summary.boneKg != null) {
                            drawWabiCompositionStrip(summary.muscleKg, summary.fatMassKg, summary.boneKg, pal)
                        } else {
                            drawWabiPrecisionLine(summary.bmiNorm, pal)
                        }
                    )
                } else {
                    views.setTextViewText(R.id.widget_scan_main, "Ready")
                    views.setTextViewText(R.id.widget_scan_sub, "Tap Scan to weigh in")
                    views.setImageViewBitmap(R.id.widget_scan_chart, drawWabiPrecisionLine(0f, pal))
                }
                views.setTextViewText(R.id.widget_scan_hint, "BLE 0xFE95 • 90s")
            }
        }

        // Configure tactile Start/Stop Scan button & PendingIntent
        if (active) {
            views.setTextViewText(R.id.widget_scan_btn, "Stop Scan")
            views.setTextColor(R.id.widget_scan_btn, pal.red)
            views.setInt(
                R.id.widget_scan_btn,
                "setBackgroundResource",
                if (isDark) R.drawable.widget_btn_stop_sumi else R.drawable.widget_btn_stop_washi
            )
            val stopIntent = Intent(context, ScaleScanService::class.java).apply {
                action = ScaleScanService.ACTION_STOP
            }
            val stopPi = PendingIntent.getService(
                context,
                202,
                stopIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            views.setOnClickPendingIntent(R.id.widget_scan_btn, stopPi)
        } else {
            views.setTextViewText(R.id.widget_scan_btn, "Scan Scale")
            views.setTextColor(R.id.widget_scan_btn, Color.parseColor("#FAF8F4"))
            views.setInt(
                R.id.widget_scan_btn,
                "setBackgroundResource",
                if (isDark) R.drawable.widget_btn_red else R.drawable.widget_btn_red_washi
            )
            if (!hasBlePermission(context)) {
                views.setTextViewText(R.id.widget_scan_hint, "Grant Bluetooth")
                val permIntent = Intent(context, PermissionsActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK
                }
                val permPi = PendingIntent.getActivity(
                    context,
                    203,
                    permIntent,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                )
                views.setOnClickPendingIntent(R.id.widget_scan_btn, permPi)
            } else {
                val startIntent = Intent(context, ScaleScanService::class.java).apply {
                    action = ScaleScanService.ACTION_START
                }
                val startPi = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    PendingIntent.getForegroundService(
                        context,
                        201,
                        startIntent,
                        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                    )
                } else {
                    PendingIntent.getService(
                        context,
                        201,
                        startIntent,
                        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                    )
                }
                views.setOnClickPendingIntent(R.id.widget_scan_btn, startPi)
            }
        }

        mgr.updateAppWidget(widgetId, views)
    }

    // =======================================================================
    // Japanese Wabi-Sabi Widget Graphics (Exact 10:1 Aspect, Round Markers)
    // =======================================================================

    private fun drawWabiProgressBar(
        ratio: Float,
        pal: WidgetPalette,
        redTip: Boolean
    ): Bitmap {
        val bmp = Bitmap.createBitmap(BAR_W, BAR_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val top = 14f
        val bot = 22f
        val r = 4f

        paint.color = pal.track
        canvas.drawRoundRect(RectF(0f, top, BAR_W.toFloat(), bot), r, r, paint)

        val clamped = ratio.coerceIn(0f, 1f)
        if (clamped > 0.01f) {
            val fillW = max(14f, clamped * BAR_W)
            paint.color = pal.inkStrong
            canvas.drawRoundRect(RectF(0f, top, fillW, bot), r, r, paint)

            if (redTip) {
                val tipLeft = max(0f, fillW - 14f)
                paint.color = pal.red
                canvas.drawRoundRect(RectF(tipLeft, top, fillW, bot), r, r, paint)
            }
        }
        return bmp
    }

    private fun drawWabiPrecisionLine(normPos: Float, pal: WidgetPalette): Bitmap {
        val bmp = Bitmap.createBitmap(BAR_W, BAR_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val top = 15f
        val bot = 21f
        val r = 2.5f
        val gap = 6f
        val segW = (BAR_W - gap * 3f) / 4f

        for (i in 0..3) {
            val x0 = i * (segW + gap)
            paint.color = if (i == 1) pal.inkStrong else pal.track
            canvas.drawRoundRect(RectF(x0, top, x0 + segW, bot), r, r, paint)
        }

        paint.color = pal.divider
        for (i in 0..4) {
            val tx = ((i / 4f) * BAR_W).coerceIn(1.5f, BAR_W - 1.5f)
            canvas.drawRect(tx - 1f, top - 3f, tx + 1f, bot + 3f, paint)
        }

        if (normPos > 0f) {
            val cx = normPos.coerceIn(0.04f, 0.96f) * BAR_W
            val cy = BAR_H * 0.5f
            paint.color = pal.bg
            canvas.drawCircle(cx, cy, 10.5f, paint)
            paint.color = pal.red
            canvas.drawCircle(cx, cy, 7.2f, paint)
        }
        return bmp
    }

    private fun drawScanPulseLine(progress: Float, pal: WidgetPalette): Bitmap {
        val bmp = Bitmap.createBitmap(BAR_W, BAR_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val top = 15f
        val bot = 21f
        val cy = BAR_H * 0.5f
        paint.color = pal.track
        canvas.drawRoundRect(RectF(0f, top, BAR_W.toFloat(), bot), 3f, 3f, paint)

        val cx = (progress.coerceIn(0.08f, 0.92f)) * BAR_W
        paint.color = pal.inkStrong
        canvas.drawRoundRect(RectF(0f, top, cx, bot), 3f, 3f, paint)

        paint.color = pal.bg
        canvas.drawCircle(cx, cy, 10.5f, paint)
        paint.color = pal.red
        canvas.drawCircle(cx, cy, 7.2f, paint)
        return bmp
    }

    private fun drawWabiSleepStages(
        deep: Float,
        rem: Float,
        light: Float,
        awake: Float,
        pal: WidgetPalette
    ): Bitmap {
        val bmp = Bitmap.createBitmap(BAR_W, BAR_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val top = 13f
        val bot = 23f
        val r = 3.5f
        val total = max(1f, deep + rem + light + awake)

        paint.color = pal.track
        canvas.drawRoundRect(RectF(0f, top, BAR_W.toFloat(), bot), r, r, paint)

        if (deep + rem + light + awake <= 0f) {
            return bmp
        }

        val stages = listOf(
            Pair(deep, pal.inkStrong),
            Pair(rem, pal.red),
            Pair(light, pal.inkMuted),
            Pair(awake, pal.track)
        )

        var x = 0f
        val gap = 4f
        for ((mins, col) in stages) {
            val w = (mins / total) * BAR_W
            if (w > gap) {
                paint.color = col
                canvas.drawRoundRect(
                    RectF(x, top, min(BAR_W.toFloat(), x + w - gap), bot),
                    r,
                    r,
                    paint
                )
                x += w
            }
        }
        return bmp
    }

    private fun drawWabiCompositionStrip(
        muscle: Float,
        fat: Float,
        bone: Float,
        pal: WidgetPalette
    ): Bitmap {
        val bmp = Bitmap.createBitmap(BAR_W, BAR_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val top = 13f
        val bot = 23f
        val r = 3.5f
        val total = max(1f, muscle + fat + bone)

        paint.color = pal.track
        canvas.drawRoundRect(RectF(0f, top, BAR_W.toFloat(), bot), r, r, paint)

        val parts = listOf(
            Pair(muscle, pal.inkStrong),
            Pair(fat, pal.red),
            Pair(bone, pal.inkMuted)
        )
        var x = 0f
        val gap = 4f
        for ((kg, col) in parts) {
            val w = (kg / total) * BAR_W
            if (w > gap) {
                paint.color = col
                canvas.drawRoundRect(
                    RectF(x, top, min(BAR_W.toFloat(), x + w - gap), bot),
                    r,
                    r,
                    paint
                )
                x += w
            }
        }
        return bmp
    }
}
