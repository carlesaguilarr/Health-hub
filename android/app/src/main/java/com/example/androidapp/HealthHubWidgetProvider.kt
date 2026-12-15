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
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.util.TypedValue
import android.view.View
import android.widget.RemoteViews
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.NumberFormat
import java.time.LocalDate
import java.util.Locale
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Widget 1 (Modular 4x1 / 4x2 / 2x2 / 2x1): Steps & Resting HR (Google Fitbit Air)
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

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle
    ) {
        WidgetUpdater.updateActivityWidget(context, appWidgetManager, appWidgetId)
    }

    companion object {
        fun updateAllWidgets(context: Context) {
            WidgetUpdater.updateAll(context)
        }
    }
}

/**
 * Widget 2 (Modular 4x1 / 4x2 / 2x2 / 2x1): Last Sleep & Stages (Google Fitbit Air)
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

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle
    ) {
        WidgetUpdater.updateSleepWidget(context, appWidgetManager, appWidgetId)
    }
}

/**
 * Widget 3 (Modular 4x1 / 4x2 / 2x2 / 2x1): Body Composition (Xiaomi Scale S400)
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

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle
    ) {
        WidgetUpdater.updateScaleWidget(context, appWidgetManager, appWidgetId)
    }
}

internal enum class WidgetMode {
    COMPACT_4X1,
    EXPANDED_4X2,
    SQUARE_2X2,
    MINI_2X1,
}

internal data class WidgetMetrics(
    val mode: WidgetMode,
    val resizeRatio: Float,
    val scaleFactor: Float,
    val realW: Float,
    val realH: Float,
)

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
            inkMuted = Color.parseColor("#7E7870"),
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

    private fun measureWidget(mgr: AppWidgetManager, widgetId: Int): WidgetMetrics {
        val opts = try {
            mgr.getAppWidgetOptions(widgetId)
        } catch (_: Throwable) {
            Bundle.EMPTY
        }
        val ratio = opts.getFloat("hsResizeRatio", 1.0f).coerceIn(0.55f, 1.0f)
        val scale = (1.0f / ratio).coerceIn(1.0f, 1.82f)
        val rawW = opts.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 250).toFloat()
        val rawH = max(
            opts.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0),
            opts.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 90)
        ).toFloat()
        val realW = rawW * ratio
        val realH = rawH * ratio

        val colSpan = opts.getInt("semAppWidgetColumnSpan", 0)
        val rowSpan = opts.getInt("semAppWidgetRowSpan", 0)

        val mode = when {
            colSpan in 1..2 && rowSpan == 1 -> WidgetMode.MINI_2X1
            colSpan in 1..2 && rowSpan >= 2 -> WidgetMode.SQUARE_2X2
            colSpan >= 3 && rowSpan >= 2 -> WidgetMode.EXPANDED_4X2
            colSpan >= 3 && rowSpan == 1 -> WidgetMode.COMPACT_4X1
            realW < 230f && realH < 120f -> WidgetMode.MINI_2X1
            realW < 230f && realH >= 120f -> WidgetMode.SQUARE_2X2
            realW >= 230f && realH >= 135f -> WidgetMode.EXPANDED_4X2
            else -> WidgetMode.COMPACT_4X1
        }
        return WidgetMetrics(mode, ratio, scale, realW, realH)
    }

    private fun layoutFor(mode: WidgetMode): Int = when (mode) {
        WidgetMode.COMPACT_4X1 -> R.layout.widget_health_hub
        WidgetMode.EXPANDED_4X2 -> R.layout.widget_health_hub_expanded
        WidgetMode.SQUARE_2X2 -> R.layout.widget_health_hub_square
        WidgetMode.MINI_2X1 -> R.layout.widget_health_hub_mini
    }

    private fun dpToPx(context: Context, dp: Float): Int =
        (dp * context.resources.displayMetrics.density).roundToInt()

    private fun setViewSize(views: RemoteViews, viewId: Int, wDp: Float?, hDp: Float?) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (wDp != null) views.setViewLayoutWidth(viewId, wDp, TypedValue.COMPLEX_UNIT_DIP)
            if (hDp != null) views.setViewLayoutHeight(viewId, hDp, TypedValue.COMPLEX_UNIT_DIP)
        }
    }

    private fun setTopMargin(views: RemoteViews, viewId: Int, topDp: Float) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            views.setViewLayoutMargin(viewId, RemoteViews.MARGIN_TOP, topDp, TypedValue.COMPLEX_UNIT_DIP)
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

    private fun dotDrawable(isDark: Boolean, red: Boolean): Int = when {
        !red -> R.drawable.widget_dot_muted
        isDark -> R.drawable.widget_dot_red_sumi
        else -> R.drawable.widget_dot_red_washi
    }

    private fun applyModularWidgetThemeAndScale(
        context: Context,
        views: RemoteViews,
        pal: WidgetPalette,
        isDark: Boolean,
        m: WidgetMetrics,
        headerTitle: String,
        headerStamp: String,
        showRightDot: Boolean,
    ): Pair<Int, Int> {
        val s = m.scaleFactor

        views.setInt(
            R.id.widget_root,
            "setBackgroundResource",
            if (isDark) R.drawable.widget_bg else R.drawable.widget_bg_washi
        )

        val hPadPx = dpToPx(context, (if (m.mode == WidgetMode.MINI_2X1) 14f else 17f) * s)
        val vPadPx = dpToPx(context, (if (m.mode == WidgetMode.COMPACT_4X1) 11f else 14f) * s)
        views.setViewPadding(R.id.widget_root, hPadPx, vPadPx, hPadPx, vPadPx)

        // Common left column styling
        views.setTextColor(R.id.widget_left_label, pal.inkMuted)
        views.setTextColor(R.id.widget_left_badge, pal.red)
        views.setTextColor(R.id.widget_left_main, pal.inkStrong)
        views.setTextColor(R.id.widget_left_sub, pal.inkMuted)

        val labelSp: Float
        val badgeSp: Float
        val mainSp: Float
        val subSp: Float
        val chartVisualH: Float

        when (m.mode) {
            WidgetMode.EXPANDED_4X2 -> {
                labelSp = 10.5f
                badgeSp = 11f
                mainSp = 25f
                subSp = 11.5f
                chartVisualH = 34f
            }
            WidgetMode.COMPACT_4X1 -> {
                labelSp = 10f
                badgeSp = 10.5f
                mainSp = 22f
                subSp = 11f
                chartVisualH = 9f
            }
            WidgetMode.SQUARE_2X2 -> {
                labelSp = 10f
                badgeSp = 10.5f
                mainSp = 21.5f
                subSp = 10.5f
                chartVisualH = 9f
            }
            WidgetMode.MINI_2X1 -> {
                labelSp = 10f
                badgeSp = 10.5f
                mainSp = 22f
                subSp = 10.5f
                chartVisualH = 9f
            }
        }

        views.setTextViewTextSize(R.id.widget_left_label, TypedValue.COMPLEX_UNIT_SP, labelSp * s)
        views.setTextViewTextSize(R.id.widget_left_badge, TypedValue.COMPLEX_UNIT_SP, badgeSp * s)
        views.setTextViewTextSize(R.id.widget_left_main, TypedValue.COMPLEX_UNIT_SP, mainSp * s)
        views.setTextViewTextSize(R.id.widget_left_sub, TypedValue.COMPLEX_UNIT_SP, subSp * s)
        setTopMargin(views, R.id.widget_left_main, (if (m.mode == WidgetMode.MINI_2X1) 3f else 4f) * s)
        setTopMargin(views, R.id.widget_left_sub, 3f * s)
        setTopMargin(views, R.id.widget_left_chart, (if (m.mode == WidgetMode.EXPANDED_4X2) 9f else 6f) * s)
        setViewSize(views, R.id.widget_left_chart, null, chartVisualH * s)

        if (m.mode != WidgetMode.MINI_2X1) {
            views.setInt(R.id.widget_divider, "setBackgroundColor", pal.divider)
            views.setTextColor(R.id.widget_right_label, pal.inkMuted)
            views.setTextColor(R.id.widget_right_badge, pal.red)
            views.setTextColor(R.id.widget_right_main, pal.inkStrong)
            views.setTextColor(R.id.widget_right_sub, pal.inkMuted)

            views.setTextViewTextSize(R.id.widget_right_label, TypedValue.COMPLEX_UNIT_SP, labelSp * s)
            views.setTextViewTextSize(R.id.widget_right_badge, TypedValue.COMPLEX_UNIT_SP, badgeSp * s)
            views.setTextViewTextSize(R.id.widget_right_main, TypedValue.COMPLEX_UNIT_SP, mainSp * s)
            views.setTextViewTextSize(R.id.widget_right_sub, TypedValue.COMPLEX_UNIT_SP, subSp * s)
            setTopMargin(views, R.id.widget_right_main, 4f * s)
            setTopMargin(views, R.id.widget_right_sub, 3f * s)
            setTopMargin(views, R.id.widget_right_chart, (if (m.mode == WidgetMode.EXPANDED_4X2) 9f else 6f) * s)
            setViewSize(views, R.id.widget_right_chart, null, chartVisualH * s)

            if (showRightDot) {
                views.setViewVisibility(R.id.widget_right_dot, View.VISIBLE)
                views.setImageViewResource(R.id.widget_right_dot, dotDrawable(isDark, true))
                setViewSize(views, R.id.widget_right_dot, 7f * s, 7f * s)
            } else {
                views.setViewVisibility(R.id.widget_right_dot, View.GONE)
            }
        }

        if (m.mode == WidgetMode.COMPACT_4X1 || m.mode == WidgetMode.EXPANDED_4X2) {
            val gutterPx = dpToPx(context, 13f * s)
            views.setViewPadding(R.id.widget_left_col, 0, 0, gutterPx, 0)
            views.setViewPadding(R.id.widget_right_col, gutterPx, 0, 0, 0)
            setViewSize(views, R.id.widget_divider, max(1f, s), null)
        } else if (m.mode == WidgetMode.SQUARE_2X2) {
            val rowGapPx = dpToPx(context, 8f * s)
            views.setViewPadding(R.id.widget_left_col, 0, 0, 0, rowGapPx)
            views.setViewPadding(R.id.widget_right_col, 0, rowGapPx, 0, 0)
            setViewSize(views, R.id.widget_divider, null, max(1f, s))
        }

        if (m.mode == WidgetMode.EXPANDED_4X2) {
            views.setImageViewResource(R.id.widget_header_dot, dotDrawable(isDark, true))
            setViewSize(views, R.id.widget_header_dot, 7f * s, 7f * s)
            views.setTextColor(R.id.widget_header_title, pal.inkMuted)
            views.setTextViewText(R.id.widget_header_title, headerTitle)
            views.setTextViewTextSize(R.id.widget_header_title, TypedValue.COMPLEX_UNIT_SP, 10.5f * s)

            views.setInt(R.id.widget_h_divider, "setBackgroundColor", pal.divider)
            setViewSize(views, R.id.widget_h_divider, null, max(1f, s))

            val hdrPadBot = dpToPx(context, 9f * s)
            val bodyPadTop = dpToPx(context, 10f * s)
            views.setViewPadding(R.id.widget_header_row, 0, 0, 0, hdrPadBot)
            views.setViewPadding(R.id.widget_body_row, 0, bodyPadTop, 0, 0)

            if (headerStamp.isBlank()) {
                views.setViewVisibility(R.id.widget_header_stamp, View.GONE)
            } else {
                views.setViewVisibility(R.id.widget_header_stamp, View.VISIBLE)
                views.setTextViewText(R.id.widget_header_stamp, headerStamp)
                views.setTextColor(R.id.widget_header_stamp, pal.red)
                views.setTextViewTextSize(R.id.widget_header_stamp, TypedValue.COMPLEX_UNIT_SP, 10f * s)
                views.setInt(
                    R.id.widget_header_stamp,
                    "setBackgroundResource",
                    if (isDark) R.drawable.widget_hanko_sumi else R.drawable.widget_hanko_washi
                )
                val spH = dpToPx(context, 8f * s)
                val spV = dpToPx(context, 3f * s)
                views.setViewPadding(R.id.widget_header_stamp, spH, spV, spH, spV)
            }
        }

        val colVisualW = when (m.mode) {
            WidgetMode.EXPANDED_4X2, WidgetMode.COMPACT_4X1 -> max(110f, (m.realW - 60f) * 0.5f)
            WidgetMode.SQUARE_2X2 -> max(110f, m.realW - 34f)
            WidgetMode.MINI_2X1 -> max(110f, m.realW - 28f)
        }
        val bmpW = (colVisualW * 3f).roundToInt().coerceIn(240, 720)
        val bmpH = (chartVisualH * 3f).roundToInt().coerceIn(24, 150)
        return Pair(bmpW, bmpH)
    }

    private fun formatValueWithUnit(value: String, unit: String, unitColor: Int): CharSequence {
        val full = "$value $unit"
        val ss = SpannableString(full)
        val start = value.length
        ss.setSpan(RelativeSizeSpan(0.50f), start, full.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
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
    // 1. Modular Activity & Heart Widget (Fitbit Air)
    // -----------------------------------------------------------------------
    fun updateActivityWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val m = measureWidget(mgr, widgetId)
        val views = RemoteViews(context.packageName, layoutFor(m.mode))
        attachLaunchIntent(context, views, R.id.widget_root, 101)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        val daysObj = root?.optJSONObject("days")

        val nf = NumberFormat.getIntegerInstance(Locale.US)
        val keys = daysObj?.keys()?.asSequence()?.toList()?.sorted().orEmpty()
        val bestKey = keys.lastOrNull { k ->
            val d = daysObj?.optJSONObject(k)
            d != null && (!d.isNull("steps") || !d.isNull("resting_hr") || !d.isNull("hrv_rmssd"))
        } ?: keys.lastOrNull()

        var stepsRatio = 0f
        var stepsVal = 0L
        var pct = 0
        var distKm = "0.0 km"
        var kcal = "0 kcal"
        var rhrVal: Double? = null
        var hrvVal: Double? = null
        var exStr = "Ex 0m"
        val rhrSeries = ArrayList<Float>()

        if (bestKey != null && daysObj != null) {
            val d = daysObj.optJSONObject(bestKey)
            stepsVal = if (d != null && !d.isNull("steps")) d.optLong("steps", 0L) else 0L
            stepsRatio = (stepsVal.toFloat() / 10000f).coerceIn(0f, 1f)
            pct = min(999, ((stepsVal.toDouble() / 10000.0) * 100.0).toInt())

            if (d != null && !d.isNull("distance_m")) {
                distKm = String.format(Locale.US, "%.1f km", d.optDouble("distance_m", 0.0) / 1000.0)
            }
            if (d != null && !d.isNull("active_kcal")) {
                kcal = String.format(Locale.US, "%.0f kcal", d.optDouble("active_kcal", 0.0))
            }
            if (d != null && !d.isNull("exercise_min")) {
                exStr = String.format(Locale.US, "Ex %.0fm", d.optDouble("exercise_min", 0.0))
            }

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

            for (k in keys.takeLast(10)) {
                val dayItem = daysObj.optJSONObject(k) ?: continue
                if (!dayItem.isNull("resting_hr")) {
                    val v = dayItem.optDouble("resting_hr", 0.0)
                    if (v > 20.0) rhrSeries.add(v.toFloat())
                }
            }
        }

        val rhrNorm = rhrVal?.let { piecewise4ZoneNorm(it.toFloat(), 50f, 70f, 85f, 38f, 105f) } ?: 0f
        val rhrNum = rhrVal?.let { String.format(Locale.US, "%.0f", it) } ?: "–"
        val hrvStr = hrvVal?.let { String.format(Locale.US, "HRV %.0f ms", it) } ?: "HRV –"

        val headerTitle = if (bestKey != null) "ACTIVITY · $bestKey" else "ACTIVITY · FITBIT AIR"
        val (bmpW, bmpH) = applyModularWidgetThemeAndScale(
            context = context,
            views = views,
            pal = pal,
            isDark = isDark,
            m = m,
            headerTitle = headerTitle,
            headerStamp = "$pct% GOAL",
            showRightDot = rhrVal != null,
        )

        views.setTextViewText(R.id.widget_left_label, "STEPS")
        setBadge(views, R.id.widget_left_badge, if (m.mode == WidgetMode.EXPANDED_4X2) "" else "$pct%", pal.red)
        views.setTextViewText(R.id.widget_left_main, nf.format(stepsVal))
        views.setTextViewText(R.id.widget_left_sub, "$distKm • $kcal")
        views.setImageViewBitmap(
            R.id.widget_left_chart,
            drawWabiProgressBar(bmpW, bmpH, stepsRatio, pal, stepsRatio > 0.02f, m.mode == WidgetMode.EXPANDED_4X2)
        )

        if (m.mode != WidgetMode.MINI_2X1) {
            views.setTextViewText(R.id.widget_right_label, "RESTING HR")
            setBadge(views, R.id.widget_right_badge, "", pal.red)
            views.setTextViewText(R.id.widget_right_main, formatValueWithUnit(rhrNum, "bpm", pal.inkMuted))
            views.setTextViewText(R.id.widget_right_sub, "$hrvStr • $exStr")
            val rightBmp = if (m.mode == WidgetMode.EXPANDED_4X2 && rhrSeries.size >= 2) {
                drawWabiSparkline(bmpW, bmpH, rhrSeries.takeLast(7), pal, true)
            } else {
                drawWabiPrecisionLine(bmpW, bmpH, rhrNorm, pal, null)
            }
            views.setImageViewBitmap(R.id.widget_right_chart, rightBmp)
        }

        mgr.updateAppWidget(widgetId, views)
    }

    // -----------------------------------------------------------------------
    // 2. Modular Last Sleep Widget (Fitbit Air)
    // -----------------------------------------------------------------------
    private data class NightStages(
        val deepMin: Float,
        val remMin: Float,
        val lightMin: Float,
        val awakeMin: Float,
    )

    private fun extractNightStages(sObj: JSONObject): NightStages {
        val startMs = sObj.optLong("start_ms", 0L)
        val endMs = sObj.optLong("end_ms", 0L)
        val inBedMin = max(0.0, (endMs - startMs) / 60000.0)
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
        return NightStages(
            deepMin = deepMin.toFloat(),
            remMin = remMin.toFloat(),
            lightMin = (lightMin + sleepingMin).toFloat(),
            awakeMin = awakeMin.toFloat(),
        )
    }

    fun updateSleepWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val m = measureWidget(mgr, widgetId)
        val views = RemoteViews(context.packageName, layoutFor(m.mode))
        attachLaunchIntent(context, views, R.id.widget_root, 102)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        val sleepArr: JSONArray? = root?.optJSONArray("sleep")
        val sObj = if (sleepArr != null && sleepArr.length() > 0) {
            sleepArr.optJSONObject(sleepArr.length() - 1)
        } else {
            null
        }

        var asleepStr = "–h –m"
        var leftSub = "Bed – • Ef. –"
        var deepHero = "Deep –"
        var rightSub = "REM – • Light –"
        var remBadge = "REM –"
        var stampStr = "NO DATA"
        var sleepRatio = 0f
        var lastStages = NightStages(0f, 0f, 0f, 0f)
        val last7 = ArrayList<NightStages>()

        if (sObj != null) {
            val startMs = sObj.optLong("start_ms", 0L)
            val endMs = sObj.optLong("end_ms", 0L)
            val inBedMin = max(0.0, (endMs - startMs) / 60000.0)
            val bedMin = sObj.optInt("bedtime_min", 0).let { ((it % 1440) + 1440) % 1440 }
            val bedClock = String.format(Locale.US, "%02d:%02d", bedMin / 60, bedMin % 60)

            lastStages = extractNightStages(sObj)
            val asleepMin = (lastStages.deepMin + lastStages.remMin + lastStages.lightMin).toDouble()
            val effPct = if (inBedMin > 1.0) ((asleepMin / inBedMin) * 100.0).coerceIn(0.0, 100.0) else 100.0
            val remPct = if (asleepMin > 1.0) ((lastStages.remMin / asleepMin) * 100.0).coerceIn(0.0, 100.0) else 0.0

            asleepStr = String.format(Locale.US, "%dh %02dm", asleepMin.toInt() / 60, asleepMin.toInt() % 60)
            leftSub = String.format(Locale.US, "%s • Ef. %.0f%%", bedClock, effPct)
            deepHero = if (lastStages.deepMin >= 60f) {
                String.format(Locale.US, "Deep %dh %02dm", lastStages.deepMin.toInt() / 60, lastStages.deepMin.toInt() % 60)
            } else {
                String.format(Locale.US, "Deep %.0fm", lastStages.deepMin)
            }
            rightSub = String.format(Locale.US, "REM %.0fm • Light %.0fm", lastStages.remMin, lastStages.lightMin)
            remBadge = String.format(Locale.US, "REM %.0f%%", remPct)
            stampStr = String.format(Locale.US, "%.0f%% EF.", effPct)
            sleepRatio = (asleepMin.toFloat() / 480f).coerceIn(0f, 1f)

            if (sleepArr != null) {
                val startIdx = max(0, sleepArr.length() - 7)
                for (i in startIdx until sleepArr.length()) {
                    sleepArr.optJSONObject(i)?.let { last7.add(extractNightStages(it)) }
                }
            }
        }

        val (bmpW, bmpH) = applyModularWidgetThemeAndScale(
            context = context,
            views = views,
            pal = pal,
            isDark = isDark,
            m = m,
            headerTitle = "SLEEP · FITBIT AIR",
            headerStamp = stampStr,
            showRightDot = false,
        )

        views.setTextViewText(R.id.widget_left_label, "LAST SLEEP")
        setBadge(views, R.id.widget_left_badge, "", pal.red)
        views.setTextViewText(R.id.widget_left_main, asleepStr)
        views.setTextViewText(R.id.widget_left_sub, leftSub)
        views.setImageViewBitmap(
            R.id.widget_left_chart,
            drawWabiProgressBar(bmpW, bmpH, sleepRatio, pal, sleepRatio >= 0.88f, m.mode == WidgetMode.EXPANDED_4X2)
        )

        if (m.mode != WidgetMode.MINI_2X1) {
            val use7NightCols = m.mode == WidgetMode.EXPANDED_4X2 && last7.size >= 2
            views.setTextViewText(R.id.widget_right_label, if (use7NightCols) "7 NIGHTS" else "STAGES")
            setBadge(views, R.id.widget_right_badge, remBadge, pal.red)
            views.setTextViewText(R.id.widget_right_main, deepHero)
            views.setTextViewText(R.id.widget_right_sub, rightSub)
            views.setImageViewBitmap(
                R.id.widget_right_chart,
                if (use7NightCols) {
                    drawWabiSleepMiniCols(bmpW, bmpH, last7, pal)
                } else {
                    drawWabiSleepStages(
                        bmpW,
                        bmpH,
                        lastStages.deepMin,
                        lastStages.remMin,
                        lastStages.lightMin,
                        lastStages.awakeMin,
                        pal,
                    )
                }
            )
        }

        mgr.updateAppWidget(widgetId, views)
    }

    // -----------------------------------------------------------------------
    // 3. Modular Xiaomi S400 Scale Widget
    // -----------------------------------------------------------------------
    fun updateScaleWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val m = measureWidget(mgr, widgetId)
        val views = RemoteViews(context.packageName, layoutFor(m.mode))
        attachLaunchIntent(context, views, R.id.widget_root, 103)

        val root = loadStore(context)
        val (pal, isDark) = paletteFor(root)
        val summary = computeLatestScaleSummary(root)

        val deltaText = summary?.deltaKg?.let { d ->
            val sign = if (d > 0.05f) "+" else if (d < -0.05f) "−" else ""
            val absD = kotlin.math.abs(d)
            if (absD < 0.05f) "0.0 kg" else String.format(Locale.US, "%s%.1f kg", sign, absD)
        } ?: ""

        val stampText = when {
            deltaText.isNotBlank() -> deltaText
            summary != null -> "LATEST"
            else -> "NO DATA"
        }

        val (bmpW, bmpH) = applyModularWidgetThemeAndScale(
            context = context,
            views = views,
            pal = pal,
            isDark = isDark,
            m = m,
            headerTitle = "XIAOMI S400 · BODY & BIA",
            headerStamp = stampText,
            showRightDot = false,
        )

        views.setTextViewText(R.id.widget_left_label, "XIAOMI S400")
        setBadge(views, R.id.widget_left_badge, if (m.mode == WidgetMode.EXPANDED_4X2) "" else deltaText, pal.red)

        if (summary == null) {
            views.setTextViewText(R.id.widget_left_main, formatValueWithUnit("–", "kg", pal.inkMuted))
            views.setTextViewText(R.id.widget_left_sub, "Step on S400 barefoot")
            views.setImageViewBitmap(R.id.widget_left_chart, drawWabiPrecisionLine(bmpW, bmpH, 0f, pal, null))

            if (m.mode != WidgetMode.MINI_2X1) {
                views.setTextViewText(R.id.widget_right_label, "FAT / MUSCLE")
                setBadge(views, R.id.widget_right_badge, "", pal.red)
                views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "%", pal.inkMuted))
                views.setTextViewText(R.id.widget_right_sub, "Waiting measurement")
                views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(bmpW, bmpH, 0f, pal, null))
            }
            mgr.updateAppWidget(widgetId, views)
            return
        }

        views.setTextViewText(
            R.id.widget_left_main,
            formatValueWithUnit(String.format(Locale.US, "%.1f", summary.weightKg), "kg", pal.inkMuted)
        )

        val hasBia = summary.bodyFatPct != null && summary.muscleKg != null &&
            summary.fatMassKg != null && summary.boneKg != null

        if (hasBia) {
            val viscStr = summary.visceral?.let { String.format(Locale.US, "Visc %.0f", it) } ?: "Visc –"
            views.setTextViewText(
                R.id.widget_left_sub,
                String.format(Locale.US, "BMI %.1f • %s", summary.bmi, viscStr)
            )
            views.setImageViewBitmap(
                R.id.widget_left_chart,
                drawWabiCompositionStrip(bmpW, bmpH, summary.muscleKg!!, summary.fatMassKg!!, summary.boneKg!!, pal)
            )
            if (m.mode != WidgetMode.MINI_2X1) {
                views.setTextViewText(R.id.widget_right_label, "FAT / MUSCLE")
                setBadge(views, R.id.widget_right_badge, "", pal.red)
                views.setTextViewText(
                    R.id.widget_right_main,
                    formatValueWithUnit(String.format(Locale.US, "%.1f", summary.bodyFatPct), "%", pal.inkMuted)
                )
                views.setTextViewText(
                    R.id.widget_right_sub,
                    String.format(Locale.US, "%.1f kg muscle", summary.muscleKg)
                )
                val labels = if (m.mode == WidgetMode.EXPANDED_4X2) listOf("Low", "Opt", "High", "Obese") else null
                views.setImageViewBitmap(
                    R.id.widget_right_chart,
                    drawWabiPrecisionLine(bmpW, bmpH, summary.bodyFatNorm ?: 0f, pal, labels)
                )
            }
        } else {
            views.setTextViewText(R.id.widget_left_sub, String.format(Locale.US, "BMI %.1f", summary.bmi))
            val labels = if (m.mode == WidgetMode.EXPANDED_4X2) listOf("<18.5", "Opt", "25–30", ">30") else null
            views.setImageViewBitmap(
                R.id.widget_left_chart,
                drawWabiPrecisionLine(bmpW, bmpH, summary.bmiNorm, pal, labels)
            )
            if (m.mode != WidgetMode.MINI_2X1) {
                views.setTextViewText(R.id.widget_right_label, "FAT / MUSCLE")
                setBadge(views, R.id.widget_right_badge, "", pal.red)
                views.setTextViewText(R.id.widget_right_main, formatValueWithUnit("–", "%", pal.inkMuted))
                views.setTextViewText(R.id.widget_right_sub, "Step barefoot for BIA")
                views.setImageViewBitmap(R.id.widget_right_chart, drawWabiPrecisionLine(bmpW, bmpH, 0f, pal, null))
            }
        }

        mgr.updateAppWidget(widgetId, views)
    }

    // -----------------------------------------------------------------------
    // 4. Mandatory 2x1 Interactive S400 Live Weigh-in Pill
    // -----------------------------------------------------------------------
    fun updateScaleScanWidget(context: Context, mgr: AppWidgetManager, widgetId: Int) {
        val m = measureWidget(mgr, widgetId)
        val s = m.scaleFactor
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
        val padH = dpToPx(context, 13f * s)
        val padEnd = dpToPx(context, 11f * s)
        val padV = dpToPx(context, 9f * s)
        views.setViewPadding(R.id.widget_scan_root, padH, padV, padEnd, padV)
        views.setViewPadding(R.id.widget_scan_info_area, 0, 0, dpToPx(context, 8f * s), 0)

        views.setTextColor(R.id.widget_scan_label, pal.inkMuted)
        views.setTextColor(R.id.widget_scan_main, pal.inkStrong)
        views.setTextColor(R.id.widget_scan_sub, pal.inkMuted)
        views.setTextViewTextSize(R.id.widget_scan_label, TypedValue.COMPLEX_UNIT_SP, 9.5f * s)
        views.setTextViewTextSize(R.id.widget_scan_sub, TypedValue.COMPLEX_UNIT_SP, 10.5f * s)
        setViewSize(views, R.id.widget_scan_dot, 6.5f * s, 6.5f * s)
        setTopMargin(views, R.id.widget_scan_main, 2f * s)
        setTopMargin(views, R.id.widget_scan_sub, 2f * s)

        val active = ScaleScanService.isActive()
        val recentSaved = ScaleScanService.status == ScaleScanService.Status.SAVED &&
            (System.currentTimeMillis() - ScaleScanService.lastSavedAtMs) < 300_000L
        val blePerm = hasBlePermission(context)

        var mainSp = 19f

        when {
            ScaleScanService.status == ScaleScanService.Status.LISTENING -> {
                views.setImageViewResource(R.id.widget_scan_dot, dotDrawable(isDark, true))
                views.setTextViewText(R.id.widget_scan_label, "LIVE ${ScaleScanService.secondsLeft}s")
                views.setTextColor(R.id.widget_scan_label, pal.red)
                mainSp = 15.5f
                views.setTextViewText(R.id.widget_scan_main, "Listening…")
                views.setTextViewText(R.id.widget_scan_sub, "Step barefoot")
            }
            ScaleScanService.status == ScaleScanService.Status.LOCKED -> {
                views.setImageViewResource(R.id.widget_scan_dot, dotDrawable(isDark, true))
                views.setTextViewText(R.id.widget_scan_label, "LOCKED ${ScaleScanService.secondsLeft}s")
                views.setTextColor(R.id.widget_scan_label, pal.red)
                val w = ScaleScanService.liveWeightKg
                if (w != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(String.format(Locale.US, "%.1f", w), "kg", pal.inkMuted)
                    )
                } else {
                    mainSp = 15.5f
                    views.setTextViewText(R.id.widget_scan_main, "Measuring…")
                }
                views.setTextViewText(R.id.widget_scan_sub, "Keep standing")
            }
            recentSaved -> {
                views.setImageViewResource(R.id.widget_scan_dot, dotDrawable(isDark, true))
                views.setTextViewText(R.id.widget_scan_label, "SAVED")
                views.setTextColor(R.id.widget_scan_label, pal.red)
                val w = ScaleScanService.liveWeightKg ?: summary?.weightKg?.toDouble()
                if (w != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(String.format(Locale.US, "%.1f", w), "kg", pal.inkMuted)
                    )
                } else {
                    views.setTextViewText(R.id.widget_scan_main, "Saved")
                }
                val compactSub = ScaleScanService.summaryText
                    .removePrefix("Saved • ")
                    .ifBlank { "Weigh-in saved" }
                views.setTextViewText(R.id.widget_scan_sub, compactSub)
            }
            ScaleScanService.status == ScaleScanService.Status.ERROR -> {
                views.setImageViewResource(R.id.widget_scan_dot, dotDrawable(isDark, true))
                views.setTextViewText(R.id.widget_scan_label, "ERROR")
                views.setTextColor(R.id.widget_scan_label, pal.red)
                mainSp = 16f
                views.setTextViewText(R.id.widget_scan_main, "Check setup")
                views.setTextViewText(
                    R.id.widget_scan_sub,
                    ScaleScanService.detailText.ifBlank { "Open Settings" }
                )
            }
            else -> {
                views.setImageViewResource(R.id.widget_scan_dot, dotDrawable(isDark, false))
                views.setTextViewText(R.id.widget_scan_label, if (!blePerm) "SETUP" else "S400")
                if (summary != null) {
                    views.setTextViewText(
                        R.id.widget_scan_main,
                        formatValueWithUnit(
                            String.format(Locale.US, "%.1f", summary.weightKg),
                            "kg",
                            pal.inkMuted
                        )
                    )
                    val bfPart = summary.bodyFatPct?.let { String.format(Locale.US, "Fat %.1f%%", it) }
                        ?: String.format(Locale.US, "BMI %.1f", summary.bmi)
                    views.setTextViewText(
                        R.id.widget_scan_sub,
                        if (!blePerm) "Grant Bluetooth" else bfPart
                    )
                } else {
                    mainSp = 17f
                    views.setTextViewText(R.id.widget_scan_main, "Weigh in")
                    views.setTextViewText(
                        R.id.widget_scan_sub,
                        if (!blePerm) "Grant Bluetooth" else "Tap Scan"
                    )
                }
            }
        }

        views.setTextViewTextSize(R.id.widget_scan_main, TypedValue.COMPLEX_UNIT_SP, mainSp * s)

        // Tactile Action Button scaled to crisp 2x1 visual proportions
        setViewSize(views, R.id.widget_scan_btn, null, 34f * s)
        views.setTextViewTextSize(R.id.widget_scan_btn, TypedValue.COMPLEX_UNIT_SP, 12f * s)
        val btnPadH = dpToPx(context, 12f * s)
        views.setViewPadding(R.id.widget_scan_btn, btnPadH, 0, btnPadH, 0)

        if (active) {
            views.setTextViewText(R.id.widget_scan_btn, "Stop")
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
        } else if (!blePerm) {
            views.setTextViewText(R.id.widget_scan_btn, "Allow")
            views.setTextColor(R.id.widget_scan_btn, Color.parseColor("#FAF8F4"))
            views.setInt(
                R.id.widget_scan_btn,
                "setBackgroundResource",
                if (isDark) R.drawable.widget_btn_red else R.drawable.widget_btn_red_washi
            )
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
            views.setTextViewText(R.id.widget_scan_btn, "Scan")
            views.setTextColor(R.id.widget_scan_btn, Color.parseColor("#FAF8F4"))
            views.setInt(
                R.id.widget_scan_btn,
                "setBackgroundResource",
                if (isDark) R.drawable.widget_btn_red else R.drawable.widget_btn_red_washi
            )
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

        mgr.updateAppWidget(widgetId, views)
    }

    // =======================================================================
    // High-DPI Wabi-Sabi Graphics (Exact 1:1 with wabi_sabi_concept.html)
    // =======================================================================

    private fun drawWabiProgressBar(
        w: Int,
        h: Int,
        ratio: Float,
        pal: WidgetPalette,
        redTip: Boolean,
        showTicks: Boolean,
    ): Bitmap {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val padX = 4f
        val barW = w - padX * 2f
        val barH = if (showTicks) h * 0.28f else h * 0.62f
        val cy = if (showTicks) h * 0.42f else h * 0.5f
        val top = cy - barH * 0.5f
        val bot = cy + barH * 0.5f
        val r = barH * 0.5f

        paint.color = pal.track
        canvas.drawRoundRect(RectF(padX, top, padX + barW, bot), r, r, paint)

        val clamped = ratio.coerceIn(0f, 1f)
        if (clamped > 0.01f) {
            val fillW = max(barH * 1.4f, clamped * barW)
            paint.color = pal.inkStrong
            canvas.drawRoundRect(RectF(padX, top, padX + fillW, bot), r, r, paint)

            if (redTip) {
                val tipW = min(fillW, max(barH * 1.25f, 22f))
                paint.color = pal.red
                canvas.drawRoundRect(RectF(padX + fillW - tipW, top, padX + fillW, bot), r, r, paint)
            }
        }

        if (showTicks) {
            paint.color = pal.divider
            for (i in 1..3) {
                val tx = padX + (i / 4f) * barW
                canvas.drawRect(tx - 1.5f, bot + 6f, tx + 1.5f, bot + h * 0.16f, paint)
            }
            paint.color = pal.inkMuted
            paint.textSize = (h * 0.25f).coerceIn(18f, 28f)
            paint.typeface = Typeface.create(Typeface.DEFAULT, Typeface.NORMAL)
            val baseY = h - 4f
            paint.textAlign = Paint.Align.LEFT
            canvas.drawText("0", padX, baseY, paint)
            paint.textAlign = Paint.Align.CENTER
            canvas.drawText("50%", padX + barW * 0.5f, baseY, paint)
            paint.textAlign = Paint.Align.RIGHT
            canvas.drawText("100%", padX + barW, baseY, paint)
        }
        return bmp
    }

    private fun drawWabiPrecisionLine(
        w: Int,
        h: Int,
        normPos: Float,
        pal: WidgetPalette,
        zoneLabels: List<String>?,
    ): Bitmap {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val hasLabels = zoneLabels != null && zoneLabels.size == 4
        val padX = if (hasLabels) 12f else 8f
        val barW = w - padX * 2f
        val cy = if (hasLabels) h * 0.36f else h * 0.5f
        val barH = if (hasLabels) h * 0.14f else h * 0.34f
        val top = cy - barH * 0.5f
        val bot = cy + barH * 0.5f
        val r = barH * 0.5f

        val gap = 6f
        val segW = (barW - gap * 3f) / 4f
        for (i in 0..3) {
            val x0 = padX + i * (segW + gap)
            paint.color = if (i == 1) pal.inkStrong else pal.track
            canvas.drawRoundRect(RectF(x0, top, x0 + segW, bot), r, r, paint)
        }

        if (hasLabels) {
            paint.color = pal.divider
            for (i in 0..4) {
                val tx = (padX + (i / 4f) * barW).coerceIn(padX, padX + barW)
                canvas.drawRect(tx - 1.5f, top - 6f, tx + 1.5f, bot + 6f, paint)
            }
            paint.textSize = (h * 0.25f).coerceIn(18f, 26f)
            paint.textAlign = Paint.Align.CENTER
            val labelY = h - 4f
            for (i in 0..3) {
                val cx = padX + i * (segW + gap) + segW * 0.5f
                paint.color = if (i == 1) pal.inkStrong else pal.inkMuted
                paint.typeface = Typeface.create(
                    Typeface.DEFAULT,
                    if (i == 1) Typeface.BOLD else Typeface.NORMAL
                )
                canvas.drawText(zoneLabels!![i], cx, labelY, paint)
            }
        }

        if (normPos > 0f) {
            val cx = padX + normPos.coerceIn(0.04f, 0.96f) * barW
            val outerR = min(h * 0.44f, max(barH * 1.35f, 14f))
            val innerR = outerR * 0.68f
            paint.color = pal.bg
            canvas.drawCircle(cx, cy, outerR, paint)
            paint.color = pal.red
            canvas.drawCircle(cx, cy, innerR, paint)
        }
        return bmp
    }

    private fun drawWabiSparkline(
        w: Int,
        h: Int,
        values: List<Float>,
        pal: WidgetPalette,
        highlightRed: Boolean,
    ): Bitmap {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        if (values.size < 2) return bmp

        val padX = 14f
        val padTop = 14f
        val padBot = 14f
        val minV = values.minOrNull() ?: 0f
        val maxV = values.maxOrNull() ?: 1f
        val range = max(maxV - minV, 3f)

        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.color = pal.divider
        paint.strokeWidth = 2.5f
        canvas.drawLine(4f, h - 6f, w - 4f, h - 6f, paint)

        val path = Path()
        var lastX = padX
        var lastY = h * 0.5f
        val spanW = w - padX * 2f
        val spanH = max(12f, h - padTop - padBot)
        for (i in values.indices) {
            val x = padX + (i.toFloat() / (values.size - 1)) * spanW
            val y = (h - padBot) - ((values[i] - minV) / range) * spanH
            if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            lastX = x
            lastY = y
        }

        paint.style = Paint.Style.STROKE
        paint.color = pal.inkMid
        paint.strokeWidth = max(4.5f, h * 0.06f)
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        canvas.drawPath(path, paint)

        paint.style = Paint.Style.FILL
        val outerR = max(12f, h * 0.14f)
        paint.color = pal.bg
        canvas.drawCircle(lastX, lastY, outerR, paint)
        paint.color = if (highlightRed) pal.red else pal.inkStrong
        canvas.drawCircle(lastX, lastY, outerR * 0.68f, paint)
        return bmp
    }

    private fun drawWabiSleepStages(
        w: Int,
        h: Int,
        deep: Float,
        rem: Float,
        light: Float,
        awake: Float,
        pal: WidgetPalette,
    ): Bitmap {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)

        val padX = 4f
        val barW = w - padX * 2f
        val barH = h * 0.66f
        val cy = h * 0.5f
        val top = cy - barH * 0.5f
        val bot = cy + barH * 0.5f
        val r = barH * 0.5f
        val outer = RectF(padX, top, padX + barW, bot)

        paint.color = pal.track
        canvas.drawRoundRect(outer, r, r, paint)

        val total = deep + rem + light + awake
        if (total <= 0f) return bmp

        val clipPath = Path().apply { addRoundRect(outer, r, r, Path.Direction.CW) }
        canvas.save()
        canvas.clipPath(clipPath)

        val stages = listOf(
            Pair(deep, pal.inkStrong),
            Pair(rem, pal.red),
            Pair(light, pal.inkMuted),
            Pair(awake, pal.track),
        )
        var x = padX
        val gap = 5f
        for ((mins, col) in stages) {
            val segW = (mins / total) * barW
            if (segW > 2f) {
                paint.color = col
                val segEnd = if (x + segW >= padX + barW - 2f) padX + barW else x + segW - gap
                if (segEnd > x) {
                    canvas.drawRect(x, top, segEnd, bot, paint)
                }
                x += segW
            }
        }
        canvas.restore()
        return bmp
    }

    private fun drawWabiSleepMiniCols(
        w: Int,
        h: Int,
        nights: List<NightStages>,
        pal: WidgetPalette,
    ): Bitmap {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        if (nights.isEmpty()) return bmp

        val padX = 8f
        val padTop = 8f
        val padBot = 6f
        val chartW = w - padX * 2f
        val chartH = max(24f, h - padTop - padBot)
        val chartB = padTop + chartH

        val maxMin = nights.maxOfOrNull { it.deepMin + it.remMin + it.lightMin }
            ?.coerceAtLeast(540f) ?: 540f

        paint.color = pal.divider
        paint.strokeWidth = 2f
        canvas.drawLine(padX, chartB, padX + chartW, chartB, paint)

        // Subtle dashed 7h target hairline
        val targetY = chartB - (420f / maxMin) * chartH
        paint.color = Color.argb(115, Color.red(pal.red), Color.green(pal.red), Color.blue(pal.red))
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 2.5f
        paint.pathEffect = DashPathEffect(floatArrayOf(9f, 7f), 0f)
        canvas.drawLine(padX, targetY, padX + chartW, targetY, paint)
        paint.pathEffect = null
        paint.style = Paint.Style.FILL

        val n = nights.size
        val slotW = chartW / n.toFloat()
        val colW = (slotW * 0.56f).coerceIn(18f, 44f)

        for (i in nights.indices) {
            val s = nights[i]
            val asleep = max(1f, s.deepMin + s.remMin + s.lightMin)
            val totalPx = ((asleep / maxMin) * chartH).coerceIn(6f, chartH)
            val isLast = i == n - 1
            val cx = padX + (i + 0.5f) * slotW
            val x0 = cx - colW * 0.5f
            val x1 = cx + colW * 0.5f
            val colTop = chartB - totalPx

            val deepPx = (s.deepMin / asleep) * totalPx
            val remPx = (s.remMin / asleep) * totalPx
            val lightPx = max(0f, totalPx - deepPx - remPx)

            val outer = RectF(x0, colTop, x1, chartB)
            val clip = Path().apply { addRoundRect(outer, 6f, 6f, Path.Direction.CW) }
            canvas.save()
            canvas.clipPath(clip)

            val alpha = if (isLast) 255 else 185
            var curB = chartB
            for ((segH, baseCol) in listOf(
                Pair(deepPx, pal.inkStrong),
                Pair(remPx, pal.red),
                Pair(lightPx, pal.inkMuted),
            )) {
                if (segH >= 1.5f) {
                    val segT = max(colTop, curB - segH)
                    paint.color = baseCol
                    paint.alpha = alpha
                    canvas.drawRect(x0, segT, x1, curB, paint)
                    curB = segT
                }
            }
            paint.alpha = 255
            canvas.restore()

            if (isLast) {
                paint.style = Paint.Style.STROKE
                paint.strokeWidth = 3.5f
                paint.color = pal.red
                canvas.drawRoundRect(
                    RectF(x0 - 4f, colTop - 4f, x1 + 4f, chartB + 1f),
                    8f,
                    8f,
                    paint
                )
                paint.style = Paint.Style.FILL
            }
        }
        return bmp
    }

    private fun drawWabiCompositionStrip(
        w: Int,
        h: Int,
        muscle: Float,
        fat: Float,
        bone: Float,
        pal: WidgetPalette,
    ): Bitmap {
        return drawWabiSleepStages(w, h, muscle, fat, bone, 0f, pal)
    }
}
