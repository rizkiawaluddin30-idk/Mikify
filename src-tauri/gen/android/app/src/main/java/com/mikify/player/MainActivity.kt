package com.mikify.player

import android.Manifest
import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.hardware.usb.UsbManager
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.DocumentsContract
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
  private var mediaBridge: MikifyMediaBridge? = null
  private var wryWebView: WebView? = null
  private var backCallback: OnBackPressedCallback? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    requestRuntimePermissionsIfNeeded()
    val cb = object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val wv = wryWebView
        if (wv == null) {
          isEnabled = false
          onBackPressedDispatcher.onBackPressed()
          return
        }
        wv.evaluateJavascript("(function(){ return (window.__mikifyHandleBack && window.__mikifyHandleBack()) ? '1' : '0'; })()") { result ->
          if (result != "\"1\"") {
            isEnabled = false
            onBackPressedDispatcher.onBackPressed()
          }
        }
      }
    }
    backCallback = cb
    onBackPressedDispatcher.addCallback(this, cb)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    wryWebView = webView
    webView.settings.mediaPlaybackRequiresUserGesture = false
    val bridge = MikifyMediaBridge(this, webView)
    mediaBridge = bridge
    webView.addJavascriptInterface(bridge, "MikifyMedia")
  }

  override fun onResume() {
    super.onResume()
    backCallback?.isEnabled = true
    wryWebView?.onResume()
    wryWebView?.resumeTimers()
  }

  override fun onPause() {
    super.onPause()
    if (MikifyPlaybackService.isPlayingActive) {
      wryWebView?.onResume()
      wryWebView?.resumeTimers()
    }
  }

  override fun onStop() {
    super.onStop()
    if (MikifyPlaybackService.isPlayingActive) {
      wryWebView?.resumeTimers()
    }
  }

  fun applyRetroDisplayMode(mode: String) {
    runOnUiThread {
      val controller = WindowCompat.getInsetsController(window, window.decorView)
      controller.systemBarsBehavior =
        WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      when (mode) {
        "walkman" -> {
          requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
          controller.hide(WindowInsetsCompat.Type.systemBars())
        }
        "ipod" -> {
          requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
          controller.hide(WindowInsetsCompat.Type.systemBars())
        }
        else -> {
          requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
          controller.show(WindowInsetsCompat.Type.systemBars())
        }
      }
    }
  }

  override fun onDestroy() {
    mediaBridge?.release()
    mediaBridge = null
    super.onDestroy()
  }

  private fun requestRuntimePermissionsIfNeeded() {
    val perms = mutableListOf<String>()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      if (ContextCompat.checkSelfPermission(this, Manifest.permission.READ_MEDIA_AUDIO) != PackageManager.PERMISSION_GRANTED) {
        perms.add(Manifest.permission.READ_MEDIA_AUDIO)
      }
      if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
        perms.add(Manifest.permission.POST_NOTIFICATIONS)
      }
    } else {
      if (ContextCompat.checkSelfPermission(this, Manifest.permission.READ_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
        perms.add(Manifest.permission.READ_EXTERNAL_STORAGE)
      }
    }
    if (perms.isNotEmpty()) {
      ActivityCompat.requestPermissions(this, perms.toTypedArray(), 1001)
    }
  }
}

private class MikifyMediaBridge(
  private val activity: MainActivity,
  private val webView: WebView,
) {
  private var mediaPlayer: MediaPlayer? = null
  private val usbAudio = UsbAudioHelper(activity)

  private val usbReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context?, intent: Intent?) {
      when (intent?.action) {
        UsbAudioHelper.ACTION_USB_PERMISSION -> {
          val granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
          dispatchJs("window.__mikifyUsbPermission && window.__mikifyUsbPermission($granted);")
        }
        UsbManager.ACTION_USB_DEVICE_ATTACHED -> {
          usbAudio.findAudioDac()?.let { dev ->
            if (!usbAudio.hasPermission(dev)) usbAudio.requestPermission(dev)
          }
        }
        UsbManager.ACTION_USB_DEVICE_DETACHED -> {
          if (usbAudio.isStreamActive) {
            usbAudio.closeStream()
            dispatchJs("window.__mikifyUsbDetached && window.__mikifyUsbDetached();")
          }
        }
      }
    }
  }

  init {
    MikifyPlaybackService.onMediaAction = { action ->
      dispatchJs("window.__mikifyMediaAction && window.__mikifyMediaAction('$action');")
    }
    MikifyPlaybackService.onYtBgEvent = { script ->
      dispatchJs(script)
    }

    val filter = IntentFilter().apply {
      addAction(UsbAudioHelper.ACTION_USB_PERMISSION)
      addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
      addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      activity.registerReceiver(usbReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
    } else {
      @Suppress("UnspecifiedRegisterReceiverFlag")
      activity.registerReceiver(usbReceiver, filter)
    }
  }

  private fun dispatchJs(script: String) {
    activity.runOnUiThread {
      webView.evaluateJavascript(script, null)
    }
  }

  @JavascriptInterface
  fun updateMetadata(
    title: String,
    artist: String,
    album: String,
    artworkUrl: String,
    isPlaying: Boolean,
    durationMs: Long,
    isWebAudio: Boolean,
    positionMs: Long,
  ) {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_UPDATE
      putExtra(MikifyPlaybackService.EXTRA_TITLE, title)
      putExtra(MikifyPlaybackService.EXTRA_ARTIST, artist)
      putExtra(MikifyPlaybackService.EXTRA_ALBUM, album)
      putExtra(MikifyPlaybackService.EXTRA_ARTWORK, artworkUrl)
      putExtra(MikifyPlaybackService.EXTRA_IS_PLAYING, isPlaying)
      putExtra(MikifyPlaybackService.EXTRA_DURATION_MS, durationMs)
      putExtra(MikifyPlaybackService.EXTRA_IS_WEB_AUDIO, isWebAudio)
      putExtra(MikifyPlaybackService.EXTRA_POSITION_MS, positionMs)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      activity.startForegroundService(intent)
    } else {
      activity.startService(intent)
    }
  }

  @JavascriptInterface
  fun clear() {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_STOP
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun pickMusicFolder() {
    activity.runOnUiThread {
      val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
        addFlags(
          Intent.FLAG_GRANT_READ_URI_PERMISSION or
            Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
        )
      }
      activity.launchActivityForResult(intent) { result ->
        if (result?.resultCode == Activity.RESULT_OK) {
          val uri = result.data?.data
          if (uri != null) {
            try {
              activity.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
              )
            } catch (_: Exception) {
            }
            val resolved = resolveTreeUriToPath(uri)
            if (resolved != null) {
              val escaped = resolved.replace("\\", "\\\\").replace("'", "\\'")
              dispatchJs("window.__mikifyFolderPicked && window.__mikifyFolderPicked('$escaped');")
            } else {
              dispatchJs("window.__mikifyFolderPickError && window.__mikifyFolderPickError('Selected folder path could not be resolved.');")
            }
          }
        }
      }
    }
  }

  private fun resolveTreeUriToPath(uri: Uri): String? {
    return try {
      val docId = DocumentsContract.getTreeDocumentId(uri)
      val parts = docId.split(":")
      val volume = parts.getOrNull(0) ?: return null
      val rel = parts.getOrNull(1) ?: ""
      if (volume.equals("primary", ignoreCase = true)) {
        val base = Environment.getExternalStorageDirectory().absolutePath
        if (rel.isEmpty()) base else "$base/$rel"
      } else {
        if (rel.isEmpty()) "/storage/$volume" else "/storage/$volume/$rel"
      }
    } catch (_: Exception) {
      null
    }
  }

  fun release() {
    MikifyPlaybackService.onMediaAction = null
    MikifyPlaybackService.onYtBgEvent = null
    try {
      activity.unregisterReceiver(usbReceiver)
    } catch (_: Exception) {
    }
    try {
      mediaPlayer?.release()
      mediaPlayer = null
    } catch (_: Exception) {
    }
    try {
      usbAudio.closeStream()
    } catch (_: Exception) {
    }
  }

  @JavascriptInterface
  fun playLocal(filePath: String) {
    activity.runOnUiThread {
      try {
        mediaPlayer?.release()
        mediaPlayer = null
        val mp = MediaPlayer().apply {
          setAudioAttributes(
            AudioAttributes.Builder()
              .setUsage(AudioAttributes.USAGE_MEDIA)
              .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
              .build(),
          )
          setDataSource(filePath)
          setOnPreparedListener {
            it.start()
            dispatchJs("window.__mikifyLocalState && window.__mikifyLocalState('playing', ${it.duration});")
          }
          setOnCompletionListener {
            dispatchJs("window.__mikifyLocalEnded && window.__mikifyLocalEnded();")
          }
          setOnErrorListener { _, what, extra ->
            dispatchJs("window.__mikifyLocalError && window.__mikifyLocalError('Playback error ($what/$extra)');")
            true
          }
          prepareAsync()
        }
        mediaPlayer = mp
      } catch (e: Exception) {
        dispatchJs("window.__mikifyLocalError && window.__mikifyLocalError('Cannot play file: ${e.message?.replace("'", "")}');")
      }
    }
  }

  @JavascriptInterface
  fun pauseLocal() {
    activity.runOnUiThread {
      try {
        if (mediaPlayer?.isPlaying == true) {
          mediaPlayer?.pause()
          dispatchJs("window.__mikifyLocalState && window.__mikifyLocalState('paused', ${mediaPlayer?.duration ?: 0});")
        }
      } catch (_: Exception) {
      }
    }
  }

  @JavascriptInterface
  fun resumeLocal() {
    activity.runOnUiThread {
      try {
        if (mediaPlayer != null && mediaPlayer?.isPlaying == false) {
          mediaPlayer?.start()
          dispatchJs("window.__mikifyLocalState && window.__mikifyLocalState('playing', ${mediaPlayer?.duration ?: 0});")
        }
      } catch (_: Exception) {
      }
    }
  }

  @JavascriptInterface
  fun stopLocal() {
    activity.runOnUiThread {
      try {
        mediaPlayer?.stop()
        mediaPlayer?.release()
        mediaPlayer = null
      } catch (_: Exception) {
      }
    }
  }

  @JavascriptInterface
  fun seekLocal(ms: Int) {
    activity.runOnUiThread {
      try {
        mediaPlayer?.seekTo(ms)
      } catch (_: Exception) {
      }
    }
  }

  @JavascriptInterface
  fun setVolumeLocal(vol: Float) {
    activity.runOnUiThread {
      try {
        val v = vol.coerceIn(0f, 1f)
        mediaPlayer?.setVolume(v, v)
      } catch (_: Exception) {
      }
    }
  }

  @JavascriptInterface
  fun getPositionMs(): Int {
    return try {
      mediaPlayer?.currentPosition ?: 0
    } catch (_: Exception) {
      0
    }
  }

  @JavascriptInterface
  fun getUsbDacInfo(): String {
    val dev = usbAudio.findAudioDac() ?: return "{\"connected\":false}"
    val name = (dev.productName ?: "USB Audio DAC").replace("\"", "")
    val permitted = usbAudio.hasPermission(dev)
    if (!permitted) {
      usbAudio.requestPermission(dev)
    }
    val dbg = usbAudio.lastDebugInfo.replace("\"", "'")
    return "{\"connected\":true,\"permitted\":$permitted,\"name\":\"$name\",\"activeSampleRate\":${usbAudio.activeSampleRate},\"activeBitDepth\":${usbAudio.activeBitDepth},\"verified\":${usbAudio.sampleRateVerified},\"debug\":\"$dbg\"}"
  }

  @JavascriptInterface
  fun startUsbStream(sampleRate: Int, channels: Int, bitDepth: Int): Boolean {
    try {
      mediaPlayer?.stop()
      mediaPlayer?.release()
      mediaPlayer = null
    } catch (_: Exception) {
    }
    return usbAudio.openStream(sampleRate, channels, bitDepth)
  }

  @JavascriptInterface
  fun pauseUsbStream() {
    usbAudio.setPaused(true)
  }

  @JavascriptInterface
  fun resumeUsbStream() {
    usbAudio.setPaused(false)
  }

  @JavascriptInterface
  fun flushUsbStream() {
    usbAudio.flush()
  }

  @JavascriptInterface
  fun stopUsbStream() {
    usbAudio.closeStream()
  }

  @JavascriptInterface
  fun isUsbStreamActive(): Boolean = usbAudio.isStreamActive

  @JavascriptInterface
  fun isUsbSampleRateVerified(): Boolean = usbAudio.sampleRateVerified

  @JavascriptInterface
  fun getUsbPlayedFrames(): Long = usbAudio.getPlayedFrames()

  @JavascriptInterface
  fun getUsbActiveBitDepth(): Int = usbAudio.activeBitDepth

  @JavascriptInterface
  fun getUsbActiveBytesPerSample(): Int = usbAudio.activeBytesPerSample

  @JavascriptInterface
  fun ytPlay(videoId: String, volumePercent: Int) {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_PLAY
      putExtra(MikifyPlaybackService.EXTRA_VIDEO_ID, videoId)
      putExtra(MikifyPlaybackService.EXTRA_VOLUME, volumePercent)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      activity.startForegroundService(intent)
    } else {
      activity.startService(intent)
    }
  }

  @JavascriptInterface
  fun ytPause() {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_PAUSE
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun ytResume() {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_RESUME
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun ytSeek(ms: Int) {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_SEEK
      putExtra(MikifyPlaybackService.EXTRA_SEEK_MS, ms)
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun ytSetVolume(volumePercent: Int) {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_VOLUME
      putExtra(MikifyPlaybackService.EXTRA_VOLUME, volumePercent)
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun ytStop() {
    val intent = Intent(activity, MikifyPlaybackService::class.java).apply {
      action = MikifyPlaybackService.ACTION_YT_STOP
    }
    activity.startService(intent)
  }

  @JavascriptInterface
  fun setRetroDisplayMode(mode: String) {
    activity.applyRetroDisplayMode(mode)
  }
}
