package com.mikify.player

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.MediaMetadata
import android.media.MediaPlayer
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Bundle
import android.util.Base64
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.net.URL
import java.util.concurrent.Executors

class MainActivity : TauriActivity() {
  private var mediaBridge: MikifyMediaBridge? = null
  private var wryWebView: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    requestRuntimePermissionsIfNeeded()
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
    wryWebView?.onResume()
    wryWebView?.resumeTimers()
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
  companion object {
    private const val CHANNEL_ID = "mikify_playback"
    private const val NOTIF_ID = 4201
    private const val ACTION_PREV = "com.mikify.player.ACTION_PREV"
    private const val ACTION_TOGGLE = "com.mikify.player.ACTION_TOGGLE"
    private const val ACTION_NEXT = "com.mikify.player.ACTION_NEXT"
  }

  private val notifManager =
    activity.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
  private val executor = Executors.newSingleThreadExecutor()
  private val mediaSession: MediaSession = MediaSession(activity, "MikifyMediaSession")
  private var mediaPlayer: MediaPlayer? = null
  private val usbAudio = UsbAudioHelper(activity)
  private var lastArtworkUrl: String = ""
  private var lastBitmap: Bitmap? = null

  private val actionReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context?, intent: Intent?) {
      when (intent?.action) {
        ACTION_PREV -> dispatchAction("prev")
        ACTION_TOGGLE -> dispatchAction("toggle")
        ACTION_NEXT -> dispatchAction("next")
        UsbAudioHelper.ACTION_USB_PERMISSION -> {
          val granted = intent.getBooleanExtra(android.hardware.usb.UsbManager.EXTRA_PERMISSION_GRANTED, false)
          dispatchJs("window.__mikifyUsbPermission && window.__mikifyUsbPermission($granted);")
        }
        android.hardware.usb.UsbManager.ACTION_USB_DEVICE_ATTACHED -> {
          usbAudio.findAudioDac()?.let { dev ->
            if (!usbAudio.hasPermission(dev)) usbAudio.requestPermission(dev)
          }
        }
      }
    }
  }

  init {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val channel = NotificationChannel(
        CHANNEL_ID,
        "Mikify Playback",
        NotificationManager.IMPORTANCE_LOW,
      ).apply {
        setShowBadge(false)
        setSound(null, null)
      }
      notifManager.createNotificationChannel(channel)
    }

    mediaSession.setCallback(object : MediaSession.Callback() {
      override fun onPlay() = dispatchAction("play")
      override fun onPause() = dispatchAction("pause")
      override fun onSkipToNext() = dispatchAction("next")
      override fun onSkipToPrevious() = dispatchAction("prev")
      override fun onStop() = dispatchAction("pause")
    })
    mediaSession.isActive = true

    val filter = IntentFilter().apply {
      addAction(ACTION_PREV)
      addAction(ACTION_TOGGLE)
      addAction(ACTION_NEXT)
      addAction(UsbAudioHelper.ACTION_USB_PERMISSION)
      addAction(android.hardware.usb.UsbManager.ACTION_USB_DEVICE_ATTACHED)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      activity.registerReceiver(actionReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
    } else {
      @Suppress("UnspecifiedRegisterReceiverFlag")
      activity.registerReceiver(actionReceiver, filter)
    }
  }

  private fun dispatchAction(action: String) {
    activity.runOnUiThread {
      webView.evaluateJavascript("window.__mikifyMediaAction && window.__mikifyMediaAction('$action');", null)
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
  ) {
    executor.execute {
      if (artworkUrl != lastArtworkUrl) {
        lastArtworkUrl = artworkUrl
        lastBitmap = loadBitmap(artworkUrl)
      }
      val bmp = lastBitmap

      val metaBuilder = MediaMetadata.Builder()
        .putString(MediaMetadata.METADATA_KEY_TITLE, title)
        .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
        .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
      if (durationMs > 0) {
        metaBuilder.putLong(MediaMetadata.METADATA_KEY_DURATION, durationMs)
      }
      if (bmp != null) {
        metaBuilder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, bmp)
      }
      mediaSession.setMetadata(metaBuilder.build())

      val stateCode = if (isPlaying) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
      val actions = PlaybackState.ACTION_PLAY or
        PlaybackState.ACTION_PAUSE or
        PlaybackState.ACTION_PLAY_PAUSE or
        PlaybackState.ACTION_SKIP_TO_NEXT or
        PlaybackState.ACTION_SKIP_TO_PREVIOUS
      val pbState = PlaybackState.Builder()
        .setActions(actions)
        .setState(stateCode, PlaybackState.PLAYBACK_POSITION_UNKNOWN, if (isPlaying) 1.0f else 0.0f)
        .build()
      mediaSession.setPlaybackState(pbState)

      postNotification(title, artist, bmp, isPlaying)
    }
  }

  @JavascriptInterface
  fun clear() {
    executor.execute {
      val pbState = PlaybackState.Builder()
        .setState(PlaybackState.STATE_STOPPED, 0L, 0.0f)
        .build()
      mediaSession.setPlaybackState(pbState)
      notifManager.cancel(NOTIF_ID)
    }
  }

  fun release() {
    try {
      activity.unregisterReceiver(actionReceiver)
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
    mediaSession.isActive = false
    mediaSession.release()
    executor.shutdownNow()
  }

  private fun dispatchJs(script: String) {
    activity.runOnUiThread {
      webView.evaluateJavascript(script, null)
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
    return "{\"connected\":true,\"permitted\":$permitted,\"name\":\"$name\",\"activeSampleRate\":${usbAudio.activeSampleRate},\"activeBitDepth\":${usbAudio.activeBitDepth}}"
  }

  @JavascriptInterface
  fun startUsbStream(sampleRate: Int, channels: Int, bitDepth: Int): Boolean {
    stopLocal()
    return usbAudio.openStream(sampleRate, channels, bitDepth)
  }

  @JavascriptInterface
  fun writeUsbPcmBase64(b64: String): Int {
    return try {
      val bytes = Base64.decode(b64, Base64.DEFAULT)
      usbAudio.writePcm(bytes, bytes.size)
    } catch (_: Exception) {
      0
    }
  }

  @JavascriptInterface
  fun stopUsbStream() {
    usbAudio.closeStream()
  }

  @JavascriptInterface
  fun getUsbPlayedFrames(): Long {
    return usbAudio.getPlayedFrames()
  }

  @JavascriptInterface
  fun getUsbActiveBitDepth(): Int {
    return usbAudio.activeBitDepth
  }

  @JavascriptInterface
  fun getUsbActiveBytesPerSample(): Int {
    return usbAudio.activeBytesPerSample
  }

  private fun loadBitmap(url: String): Bitmap? {
    if (url.isBlank()) return null
    return try {
      if (url.startsWith("http://") || url.startsWith("https://")) {
        URL(url).openStream().use { BitmapFactory.decodeStream(it) }
      } else {
        val path = url.removePrefix("file:///").removePrefix("file://")
        BitmapFactory.decodeFile(path)
      }
    } catch (_: Exception) {
      null
    }
  }

  @SuppressLint("LaunchActivityFromNotification")
  private fun postNotification(title: String, artist: String, bmp: Bitmap?, isPlaying: Boolean) {
    val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    val launchIntent = activity.packageManager.getLaunchIntentForPackage(activity.packageName)
    val contentIntent = PendingIntent.getActivity(activity, 0, launchIntent, flags)

    val prevIntent = PendingIntent.getBroadcast(activity, 1, Intent(ACTION_PREV).setPackage(activity.packageName), flags)
    val toggleIntent = PendingIntent.getBroadcast(activity, 2, Intent(ACTION_TOGGLE).setPackage(activity.packageName), flags)
    val nextIntent = PendingIntent.getBroadcast(activity, 3, Intent(ACTION_NEXT).setPackage(activity.packageName), flags)

    val toggleIcon = if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play
    val toggleLabel = if (isPlaying) "Pause" else "Play"

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Notification.Builder(activity, CHANNEL_ID)
    } else {
      @Suppress("DEPRECATION")
      Notification.Builder(activity)
    }

    builder
      .setSmallIcon(R.mipmap.ic_launcher_foreground)
      .setContentTitle(title)
      .setContentText(artist)
      .setContentIntent(contentIntent)
      .setOngoing(isPlaying)
      .setOnlyAlertOnce(true)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .addAction(Notification.Action.Builder(android.R.drawable.ic_media_previous, "Previous", prevIntent).build())
      .addAction(Notification.Action.Builder(toggleIcon, toggleLabel, toggleIntent).build())
      .addAction(Notification.Action.Builder(android.R.drawable.ic_media_next, "Next", nextIntent).build())
      .style = Notification.MediaStyle()
      .setMediaSession(mediaSession.sessionToken)
      .setShowActionsInCompactView(0, 1, 2)

    if (bmp != null) {
      builder.setLargeIcon(bmp)
    }

    notifManager.notify(NOTIF_ID, builder.build())
  }
}
