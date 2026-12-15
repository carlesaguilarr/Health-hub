package com.example.androidapp

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent

/**
 * Widget 4 (4x2): Interactive Xiaomi S400 Live Weigh-in Controller.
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

    override fun onDisabled(context: Context) {
        try {
            context.stopService(Intent(context, ScaleScanService::class.java))
        } catch (_: Throwable) {
        }
        super.onDisabled(context)
    }
}
