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
    packetsPerSec: Int,
  ): Boolean

  external fun nativeSetPaused(paused: Boolean)
  external fun nativeFlush()
  external fun nativeStop()
  external fun nativeGetPlayedFrames(): Long
}

data class UsbStreamConfig(
  val iface: Int,
  val acIface: Int,
  val altSetting: Int,
  val epAddr: Int,
  val maxPacketSize: Int,
  val bInterval: Int,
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
  private var claimedAcIface: android.hardware.usb.UsbInterface? = null
  var activeSampleRate: Int = 0
    private set
  var activeBitDepth: Int = 0
    private set
  var activeBytesPerSample: Int = 2
    private set
  var sampleRateVerified: Boolean = false
    private set
  var isStreamActive: Boolean = false
    private set
  var lastDebugInfo: String = ""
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
    val candidates = configs.filter {
      it.channels == channels && it.bitDepth >= bitDepth && (it.sampleRates.isEmpty() || it.sampleRates.contains(sampleRate))
    }.sortedWith(compareBy<UsbStreamConfig>(
      {
        val div = 1 shl (it.bInterval.coerceIn(1, 16) - 1)
        val base = if (it.isUac2) 8000 else 1000
        val pps = (base / div).coerceAtLeast(1000)
        val needed = ((sampleRate + pps - 1) / pps) * it.channels * it.bytesPerSample
        if (it.maxPacketSize >= needed) 0 else 1
      },
      { it.bytesPerSample },
    ))
    val chosen = candidates.firstOrNull() ?: configs.firstOrNull {
      it.sampleRates.isEmpty() || it.sampleRates.contains(sampleRate)
    } ?: configs.firstOrNull()

    if (chosen == null) {
      conn.close()
      return false
    }

    var targetAcIface: android.hardware.usb.UsbInterface? = null
    for (idx in 0 until dev.interfaceCount) {
      val iface = dev.getInterface(idx)
      if (iface.id == chosen.acIface) {
        targetAcIface = iface
        break
      }
    }
    if (targetAcIface != null && conn.claimInterface(targetAcIface, true)) {
      claimedAcIface = targetAcIface
    }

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
      try {
        claimedAcIface?.let { conn.releaseInterface(it) }
      } catch (_: Exception) {
      }
      claimedAcIface = null
      conn.close()
      return false
    }
    claimedIface = targetIface

    val intervalDiv = 1 shl (chosen.bInterval.coerceIn(1, 16) - 1)
    val baseRate = if (chosen.isUac2) 8000 else 1000
    val packetsPerSec = (baseRate / intervalDiv).coerceAtLeast(1000)

    var verified = setAndVerifySampleRate(conn, chosen, sampleRate, packetsPerSec)

    val ok = UsbAudioNative.nativeStart(
      conn.fileDescriptor,
      chosen.iface,
      chosen.altSetting,
      chosen.epAddr,
      chosen.maxPacketSize,
      sampleRate,
      chosen.channels,
      chosen.bytesPerSample,
      packetsPerSec,
    )
    if (!ok) {
      try {
        conn.releaseInterface(targetIface)
        claimedAcIface?.let { conn.releaseInterface(it) }
      } catch (_: Exception) {
      }
      claimedIface = null
      claimedAcIface = null
      conn.close()
      return false
    }
    if (!verified) {
      verified = setAndVerifySampleRate(conn, chosen, sampleRate, packetsPerSec)
    }
    connection = conn
    activeSampleRate = sampleRate
    activeBitDepth = chosen.bitDepth
    activeBytesPerSample = chosen.bytesPerSample
    sampleRateVerified = verified
    isStreamActive = true
    return true
  }

  fun setPaused(paused: Boolean) {
    if (isStreamActive) {
      UsbAudioNative.nativeSetPaused(paused)
    }
  }

  fun flush() {
    if (isStreamActive) {
      UsbAudioNative.nativeFlush()
    }
  }

  fun getPlayedFrames(): Long = UsbAudioNative.nativeGetPlayedFrames()

  fun closeStream() {
    isStreamActive = false
    UsbAudioNative.nativeStop()
    try {
      claimedIface?.let { connection?.releaseInterface(it) }
      claimedAcIface?.let { connection?.releaseInterface(it) }
      connection?.close()
    } catch (_: Exception) {
    }
    claimedIface = null
    claimedAcIface = null
    connection = null
    activeSampleRate = 0
    activeBitDepth = 0
    activeBytesPerSample = 2
    sampleRateVerified = false
  }

  private fun setAndVerifySampleRate(
    conn: UsbDeviceConnection,
    cfg: UsbStreamConfig,
    rate: Int,
    packetsPerSec: Int,
  ): Boolean {
    if (cfg.isUac2 && cfg.clockEntityId > 0) {
      val buf = byteArrayOf(
        (rate and 0xFF).toByte(),
        ((rate shr 8) and 0xFF).toByte(),
        ((rate shr 16) and 0xFF).toByte(),
        ((rate shr 24) and 0xFF).toByte(),
      )
      val wIndex = (cfg.clockEntityId shl 8) or (cfg.acIface and 0xFF)
      val setRes = conn.controlTransfer(0x21, 0x01, 0x0100, wIndex, buf, 4, 1000)
      var getRes = -1
      var actual = 0
      if (setRes >= 0) {
        try {
          Thread.sleep(20)
        } catch (_: Exception) {
        }
        val readBuf = ByteArray(4)
        for (attempt in 0 until 3) {
          getRes = conn.controlTransfer(0xA1, 0x01, 0x0100, wIndex, readBuf, 4, 1000)
          if (getRes == 4) {
            actual = (readBuf[0].toInt() and 0xFF) or
              ((readBuf[1].toInt() and 0xFF) shl 8) or
              ((readBuf[2].toInt() and 0xFF) shl 16) or
              ((readBuf[3].toInt() and 0xFF) shl 24)
            if (actual == rate) break
          }
          try {
            Thread.sleep(15)
          } catch (_: Exception) {
          }
        }
      }
      lastDebugInfo = "UAC2 ac=${cfg.acIface} if=${cfg.iface} alt=${cfg.altSetting} clk=${cfg.clockEntityId} bInt=${cfg.bInterval} pps=$packetsPerSec sub=${cfg.bytesPerSample} bit=${cfg.bitDepth} set=$setRes get=$getRes act=$actual"
      return setRes >= 0 && getRes == 4 && actual == rate
    } else {
      val buf = byteArrayOf(
        (rate and 0xFF).toByte(),
        ((rate shr 8) and 0xFF).toByte(),
        ((rate shr 16) and 0xFF).toByte(),
      )
      val setRes = conn.controlTransfer(0x22, 0x01, 0x0100, cfg.epAddr, buf, 3, 1000)
      var getRes = -1
      var actual = 0
      if (setRes >= 0) {
        try {
          Thread.sleep(20)
        } catch (_: Exception) {
        }
        val readBuf = ByteArray(3)
        for (attempt in 0 until 3) {
          getRes = conn.controlTransfer(0xA2, 0x81, 0x0100, cfg.epAddr, readBuf, 3, 1000)
          if (getRes == 3) {
            actual = (readBuf[0].toInt() and 0xFF) or
              ((readBuf[1].toInt() and 0xFF) shl 8) or
              ((readBuf[2].toInt() and 0xFF) shl 16)
            if (actual == rate) break
          }
          try {
            Thread.sleep(15)
          } catch (_: Exception) {
          }
        }
      }
      lastDebugInfo = "UAC1 ac=${cfg.acIface} if=${cfg.iface} alt=${cfg.altSetting} bInt=${cfg.bInterval} pps=$packetsPerSec sub=${cfg.bytesPerSample} bit=${cfg.bitDepth} set=$setRes get=$getRes act=$actual"
      return setRes >= 0 && getRes == 3 && actual == rate
    }
  }

  private fun parseAudioConfigs(raw: ByteArray): List<UsbStreamConfig> {
    val result = mutableListOf<UsbStreamConfig>()
    var i = 0
    var acIface = 0
    var curIface = -1
    var curAlt = 0
    var curClass = 0
    var curSubClass = 0
    var curProto = 0
    val clockSources = mutableListOf<Int>()
    val clockSelectors = mutableMapOf<Int, Int>()
    val inputTerminalClocks = mutableMapOf<Int, Int>()
    var curTerminalLink = 0
    var curIsPcm = true
    var curChannels = 2
    var curSubframe = 2
    var curBitRes = 16
    var curRates = mutableListOf<Int>()

    while (i + 1 < raw.size) {
      val len = raw[i].toInt() and 0xFF
      if (len < 2 || i + len > raw.size) break
      val type = raw[i + 1].toInt() and 0xFF

      if (type == 0x04 && len >= 9) {
        curIface = raw[i + 2].toInt() and 0xFF
        curAlt = raw[i + 3].toInt() and 0xFF
        curClass = raw[i + 5].toInt() and 0xFF
        curSubClass = raw[i + 6].toInt() and 0xFF
        curProto = raw[i + 7].toInt() and 0xFF
        if (curClass == 1 && curSubClass == 1) {
          acIface = curIface
        }
        curTerminalLink = 0
        curIsPcm = true
        curRates = mutableListOf()
      } else if (type == 0x24 && curClass == 1) {
        val subType = raw[i + 2].toInt() and 0xFF
        if (curSubClass == 1 && subType == 0x0A && len >= 4) {
          clockSources.add(raw[i + 3].toInt() and 0xFF)
        } else if (curSubClass == 1 && subType == 0x0B && len >= 6) {
          val selId = raw[i + 3].toInt() and 0xFF
          val firstPin = raw[i + 5].toInt() and 0xFF
          clockSelectors[selId] = firstPin
        } else if (curSubClass == 1 && subType == 0x02 && curProto == 0x20 && len >= 12) {
          val termId = raw[i + 3].toInt() and 0xFF
          val clkSourceId = raw[i + 7].toInt() and 0xFF
          inputTerminalClocks[termId] = clkSourceId
        } else if (curSubClass == 2 && subType == 0x01) {
          if (curProto == 0x20 && len >= 16) {
            curTerminalLink = raw[i + 3].toInt() and 0xFF
            val bFormatType = raw[i + 5].toInt() and 0xFF
            val bmFormats = (raw[i + 6].toInt() and 0xFF) or
              ((raw[i + 7].toInt() and 0xFF) shl 8) or
              ((raw[i + 8].toInt() and 0xFF) shl 16) or
              ((raw[i + 9].toInt() and 0xFF) shl 24)
            curIsPcm = (bFormatType == 1) && ((bmFormats and 0x01) != 0)
            val nrCh = raw[i + 10].toInt() and 0xFF
            if (nrCh in 1..8) curChannels = nrCh
          } else if (curProto != 0x20 && len >= 7) {
            val wFormatTag = (raw[i + 5].toInt() and 0xFF) or ((raw[i + 6].toInt() and 0xFF) shl 8)
            curIsPcm = (wFormatTag == 0x0001)
          }
        } else if (curSubClass == 2 && subType == 0x02) {
          if (curProto == 0x20 && len >= 6) {
            curSubframe = raw[i + 4].toInt() and 0xFF
            curBitRes = raw[i + 5].toInt() and 0xFF
          } else if (len >= 8) {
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
      } else if (type == 0x05 && len >= 7 && curClass == 1 && curSubClass == 2 && curAlt > 0 && curIsPcm) {
        val epAddr = raw[i + 2].toInt() and 0xFF
        val bmAttr = raw[i + 3].toInt() and 0x03
        val maxPkt = (raw[i + 4].toInt() and 0xFF) or ((raw[i + 5].toInt() and 0x07) shl 8)
        val bInterval = (raw[i + 6].toInt() and 0xFF).coerceAtLeast(1)
        if ((epAddr and 0x80) == 0 && bmAttr == 1) {
          val linkedClk = inputTerminalClocks[curTerminalLink] ?: 0
          val resolvedClk = when {
            linkedClk > 0 && clockSelectors.containsKey(linkedClk) -> clockSelectors[linkedClk] ?: linkedClk
            linkedClk > 0 -> linkedClk
            else -> clockSources.firstOrNull() ?: 0
          }
          result.add(
            UsbStreamConfig(
              iface = curIface,
              acIface = acIface,
              altSetting = curAlt,
              epAddr = epAddr,
              maxPacketSize = maxPkt,
              bInterval = bInterval,
              channels = curChannels,
              bytesPerSample = curSubframe.coerceIn(2, 4),
              bitDepth = curBitRes.coerceIn(16, 32),
              sampleRates = curRates.toList(),
              isUac2 = (curProto == 0x20),
              clockEntityId = resolvedClk,
            ),
          )
        }
      }
      i += len
    }
    return result
  }
}
