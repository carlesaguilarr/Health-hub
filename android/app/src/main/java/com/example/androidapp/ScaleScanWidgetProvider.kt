package com.example.androidapp

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.os.Bundle

/**
 * Widget 4 (Strictly 2x1): Interactive Xiaomi S400 Live Weigh-in Pill.
 * Lets the user start/stop listening for BLE 0xFE95 broadcasts directly from the home screen.
 */
class ScaleScanWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray
    ) {
        for (id in appWidgetIds) {
            WidgetUpdater.updateScaleScanWidget(context, appWidgetManager, id)
        }
    }

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle
    ) {
        WidgetUpdater.updateScaleScanWidget(context, appWidgetManager, appWidgetId)
    }

    override fun onDisabled(context: Context) {
        try {
            context.stopService(Intent(context, ScaleScanService::class.java))
        } catch (_: Throwable) {
        }
        super.onDisabled(context)
    }
}
