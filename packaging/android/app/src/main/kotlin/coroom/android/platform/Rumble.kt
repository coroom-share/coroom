package coroom.android.platform

import android.content.Context
import android.hardware.input.InputManager
import android.os.Build
import android.os.CombinedVibration
import android.os.VibrationEffect
import android.view.InputDevice
import androidx.annotation.RequiresApi

class Rumble(context: Context) {
    private val inputManager = context.getSystemService(InputManager::class.java)

    fun play(deviceId: Int, strong: Int, weak: Int) {
        val device = inputManager.getInputDevice(deviceId) ?: return
        val strongAmplitude = amplitude(strong)
        val weakAmplitude = amplitude(weak)
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                playOnManager(device, strongAmplitude, weakAmplitude)
            } else {
                playOnVibrator(device, maxOf(strongAmplitude, weakAmplitude))
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun playOnVibrator(device: InputDevice, amplitude: Int) {
        val vibrator = device.vibrator
        if (!vibrator.hasVibrator()) return
        if (amplitude == 0) {
            vibrator.cancel()
            return
        }
        val level = if (vibrator.hasAmplitudeControl()) amplitude else VibrationEffect.DEFAULT_AMPLITUDE
        vibrator.vibrate(VibrationEffect.createOneShot(HOLD_MS, level))
    }

    @RequiresApi(Build.VERSION_CODES.S)
    private fun playOnManager(device: InputDevice, strong: Int, weak: Int) {
        val manager = device.vibratorManager
        val ids = manager.vibratorIds
        if (ids.isEmpty()) return
        if (strong == 0 && weak == 0) {
            manager.cancel()
            return
        }
        val combined = CombinedVibration.startParallel()
        if (ids.size >= 2) {
            if (strong > 0) combined.addVibrator(ids[0], VibrationEffect.createOneShot(HOLD_MS, strong))
            if (weak > 0) combined.addVibrator(ids[1], VibrationEffect.createOneShot(HOLD_MS, weak))
        } else {
            combined.addVibrator(ids[0], VibrationEffect.createOneShot(HOLD_MS, maxOf(strong, weak)))
        }
        manager.vibrate(combined.combine())
    }

    private fun amplitude(level: Int): Int =
        if (level <= 0) 0 else (level.toLong() * 255 / 65_535).toInt().coerceIn(1, 255)

    private companion object {
        const val HOLD_MS = 60_000L
    }
}
