package com.mikify.player

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbManager
import android.os.Build

object UsbAudioNative {
  init {
    System.loadLibrary("mikify_usb_audio")
  }

  external fun nativeStart(
    fd: Int,
    iface: Int,
    altSetting: Int,
    epAddr: Int,
    maxPacketSize: Int,
    sampleRate: Int,
    channels: Int,
    bytesPerSample: Int,
  ): Boolean

  external fun nativeWritePcm(data: ByteArray, length: Int): Int
  external fun nativeStop()
  external fun nativeGetPlayedFrames(): Long
}

data class UsbStreamConfig(
  val iface: Int,
  val altSetting: Int,
  val epAddr: Int,
  val maxPacketSize: Int,
  val channels: Int,
  val bytesPerSample: Int,
  val bitDepth: Int,
  val sampleRates: List<Int>,
  val isUac2: Boolean,
  val clockEntityId: Int,
)

class UsbAudioHelper(private val context: Context) {
  companion object {
    const val ACTION_USB_PERMISSION = "com.mikify.player.USB_PERMISSION"
  }

  private val usbManager = context.getSystemService(Context.USB_SERVICE) as UsbManager
  private var connection: UsbDeviceConnection? = null
  private var claimedIface: android.hardware.usb.UsbInterface? = null
  var activeSampleRate: Int = 0
    private set
  var activeBitDepth: Int = 0
    private set
  var activeBytesPerSample: Int = 2
    private set

  fun findAudioDac(): UsbDevice? {
    for (dev in usbManager.deviceList.values) {
      for (i in 0 until dev.interfaceCount) {
        if (dev.getInterface(i).interfaceClass == UsbConstants.USB_CLASS_AUDIO) {
          return dev
        }
      }
    }
    return null
  }

  fun hasPermission(device: UsbDevice): Boolean = usbManager.hasPermission(device)

  fun requestPermission(device: UsbDevice) {
    val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    } else {
      PendingIntent.FLAG_UPDATE_CURRENT
    }
    val intent = Intent(ACTION_USB_PERMISSION).setPackage(context.packageName)
    val pi = PendingIntent.getBroadcast(context, 0, intent, flags)
    usbManager.requestPermission(device, pi)
  }

  fun openStream(sampleRate: Int, channels: Int, bitDepth: Int): Boolean {
    val dev = findAudioDac() ?: return false
    if (!usbManager.hasPermission(dev)) {
      requestPermission(dev)
      return false
    }
    closeStream()
    val conn = usbManager.openDevice(dev) ?: return false
    val raw = conn.rawDescriptors ?: run {
      conn.close()
      return false
    }

    val configs = parseAudioConfigs(raw)
    val chosen = configs.firstOrNull {
      it.channels == channels && it.bitDepth >= bitDepth && (it.sampleRates.isEmpty() || it.sampleRates.contains(sampleRate))
    } ?: configs.firstOrNull {
      it.sampleRates.isEmpty() || it.sampleRates.contains(sampleRate)
    } ?: configs.firstOrNull()

    if (chosen == null) {
      conn.close()
      return false
    }

    // Claim interface with force=true to detach Android's snd-usb-audio kernel driver
    var targetIface: android.hardware.usb.UsbInterface? = null
    for (idx in 0 until dev.interfaceCount) {
      val iface = dev.getInterface(idx)
      if (iface.id == chosen.iface && iface.alternateSetting == chosen.altSetting) {
        targetIface = iface
        break
      }
    }
    if (targetIface == null) {
      for (idx in 0 until dev.interfaceCount) {
        val iface = dev.getInterface(idx)
        if (iface.id == chosen.iface) {
          targetIface = iface
          break
        }
      }
    }
    if (targetIface == null || !conn.claimInterface(targetIface, true)) {
      conn.close()
      return false
    }
    claimedIface = targetIface

    // Set sample rate via UAC1 or UAC2 control transfer
    setSampleRate(conn, chosen, sampleRate)

    val ok = UsbAudioNative.nativeStart(
      conn.fileDescriptor,
      chosen.iface,
      chosen.altSetting,
      chosen.epAddr,
      chosen.maxPacketSize,
      sampleRate,
      chosen.channels,
      chosen.bytesPerSample,
    )
    if (!ok) {
      conn.close()
      return false
    }
    connection = conn
    activeSampleRate = sampleRate
    activeBitDepth = chosen.bitDepth
    activeBytesPerSample = chosen.bytesPerSample
    return true
  }

  fun writePcm(data: ByteArray, length: Int): Int {
    return UsbAudioNative.nativeWritePcm(data, length)
  }

  fun getPlayedFrames(): Long = UsbAudioNative.nativeGetPlayedFrames()

  fun closeStream() {
    UsbAudioNative.nativeStop()
    try {
      claimedIface?.let { connection?.releaseInterface(it) }
      connection?.close()
    } catch (_: Exception) {
    }
    claimedIface = null
    connection = null
    activeSampleRate = 0
    activeBitDepth = 0
    activeBytesPerSample = 2
  }

  private fun setSampleRate(conn: UsbDeviceConnection, cfg: UsbStreamConfig, rate: Int) {
    if (cfg.isUac2 && cfg.clockEntityId > 0) {
      val buf = byteArrayOf(
        (rate and 0xFF).toByte(),
        ((rate shr 8) and 0xFF).toByte(),
        ((rate shr 16) and 0xFF).toByte(),
        ((rate shr 24) and 0xFF).toByte(),
      )
      conn.controlTransfer(0x21, 0x01, 0x0100, (cfg.clockEntityId shl 8), buf, 4, 1000)
    } else {
      val buf = byteArrayOf(
        (rate and 0xFF).toByte(),
        ((rate shr 8) and 0xFF).toByte(),
        ((rate shr 16) and 0xFF).toByte(),
      )
      conn.controlTransfer(0x22, 0x01, 0x0100, cfg.epAddr, buf, 3, 1000)
    }
  }

  private fun parseAudioConfigs(raw: ByteArray): List<UsbStreamConfig> {
    val result = mutableListOf<UsbStreamConfig>()
    var i = 0
    var curIface = -1
    var curAlt = 0
    var curClass = 0
    var curSubClass = 0
    var curProto = 0
    var clockId = 0
    var curChannels = 2
    var curSubframe = 2
    var curBitRes = 16
    var curRates = mutableListOf<Int>()

    while (i + 1 < raw.size) {
      val len = raw[i].toInt() and 0xFF
      if (len < 2 || i + len > raw.size) break
      val type = raw[i + 1].toInt() and 0xFF

      if (type == 0x04 && len >= 9) { // Interface Descriptor
        curIface = raw[i + 2].toInt() and 0xFF
        curAlt = raw[i + 3].toInt() and 0xFF
        curClass = raw[i + 5].toInt() and 0xFF
        curSubClass = raw[i + 6].toInt() and 0xFF
        curProto = raw[i + 7].toInt() and 0xFF
        curRates = mutableListOf()
      } else if (type == 0x24 && curClass == 1) { // CS_INTERFACE
        val subType = raw[i + 2].toInt() and 0xFF
        if (curSubClass == 1 && subType == 0x0A && len >= 4) { // UAC2 Clock Source
          clockId = raw[i + 3].toInt() and 0xFF
        } else if (curSubClass == 2 && subType == 0x02) { // FORMAT_TYPE
          if (curProto == 0x20 && len >= 6) { // UAC2
            curSubframe = raw[i + 4].toInt() and 0xFF
            curBitRes = raw[i + 5].toInt() and 0xFF
          } else if (len >= 8) { // UAC1
            curChannels = raw[i + 4].toInt() and 0xFF
            curSubframe = raw[i + 5].toInt() and 0xFF
            curBitRes = raw[i + 6].toInt() and 0xFF
            val samFreqType = raw[i + 7].toInt() and 0xFF
            if (samFreqType > 0) {
              for (k in 0 until samFreqType) {
                val base = i + 8 + k * 3
                if (base + 2 < i + len) {
                  val r = (raw[base].toInt() and 0xFF) or
                    ((raw[base + 1].toInt() and 0xFF) shl 8) or
                    ((raw[base + 2].toInt() and 0xFF) shl 16)
                  curRates.add(r)
                }
              }
            }
          }
        }
      } else if (type == 0x05 && len >= 7 && curClass == 1 && curSubClass == 2 && curAlt > 0) { // Endpoint
        val epAddr = raw[i + 2].toInt() and 0xFF
        val bmAttr = raw[i + 3].toInt() and 0x03
        val maxPkt = (raw[i + 4].toInt() and 0xFF) or ((raw[i + 5].toInt() and 0x07) shl 8)
        if ((epAddr and 0x80) == 0 && bmAttr == 1) { // OUT Isochronous
          result.add(
            UsbStreamConfig(
              iface = curIface,
              altSetting = curAlt,
              epAddr = epAddr,
              maxPacketSize = maxPkt,
              channels = curChannels,
              bytesPerSample = curSubframe.coerceIn(2, 4),
              bitDepth = curBitRes.coerceIn(16, 32),
              sampleRates = curRates.toList(),
              isUac2 = (curProto == 0x20),
              clockEntityId = clockId,
            ),
          )
        }
      }
      i += len
    }
    return result
  }
}
