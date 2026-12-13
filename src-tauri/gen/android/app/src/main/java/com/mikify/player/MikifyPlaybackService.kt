package com.mikify.player

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.view.View
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import java.net.URL
import java.util.concurrent.Executors

class MikifyPlaybackService : Service() {
  companion object {
    const val CHANNEL_ID = "mikify_playback"
    const val NOTIF_ID = 4201
    const val ACTION_UPDATE = "com.mikify.player.SERVICE_UPDATE"
    const val ACTION_STOP = "com.mikify.player.SERVICE_STOP"
    const val ACTION_PREV = "com.mikify.player.ACTION_PREV"
    const val ACTION_TOGGLE = "com.mikify.player.ACTION_TOGGLE"
    const val ACTION_NEXT = "com.mikify.player.ACTION_NEXT"

    const val EXTRA_TITLE = "title"
    const val EXTRA_ARTIST = "artist"
    const val EXTRA_ALBUM = "album"
    const val EXTRA_ARTWORK = "artwork"
    const val EXTRA_IS_PLAYING = "isPlaying"
    const val EXTRA_DURATION_MS = "durationMs"
    const val EXTRA_POSITION_MS = "positionMs"
    const val EXTRA_IS_WEB_AUDIO = "isWebAudio"

    const val ACTION_YT_PLAY = "com.mikify.player.YT_PLAY"
    const val ACTION_YT_PAUSE = "com.mikify.player.YT_PAUSE"
    const val ACTION_YT_RESUME = "com.mikify.player.YT_RESUME"
    const val ACTION_YT_SEEK = "com.mikify.player.YT_SEEK"
    const val ACTION_YT_VOLUME = "com.mikify.player.YT_VOLUME"
    const val ACTION_YT_STOP = "com.mikify.player.YT_STOP"
    const val EXTRA_VIDEO_ID = "videoId"
    const val EXTRA_SEEK_MS = "seekMs"
    const val EXTRA_VOLUME = "volume"

    @Volatile
    var onMediaAction: ((String) -> Unit)? = null

    @Volatile
    var onYtBgEvent: ((String) -> Unit)? = null

    @Volatile
    var isPlayingActive: Boolean = false
      private set
  }

  private lateinit var notifManager: NotificationManager
  private lateinit var audioManager: AudioManager
  private lateinit var mediaSession: MediaSession
  private var wakeLock: PowerManager.WakeLock? = null
  private var focusRequest: AudioFocusRequest? = null
  private val executor = Executors.newSingleThreadExecutor()
  private var lastArtworkUrl: String = ""
  private var lastBitmap: Bitmap? = null
  private val mainHandler = Handler(Looper.getMainLooper())
  private var bgWebView: BackgroundWebView? = null
  private var bgPageReady = false
  private var pendingVideoId: String? = null
  private var pendingVolume: Int = 100
  private var isWebAudioMode: Boolean = false
  private var currentPositionMs: Long = 0L
  private var currentDurationMs: Long = 0L
  private var lastPublishedPosMs: Long = 0L
  private var lastPublishedAtMs: Long = 0L

  private class BackgroundWebView(context: Context) : WebView(context) {
    override fun onWindowVisibilityChanged(visibility: Int) {
      super.onWindowVisibilityChanged(View.VISIBLE)
    }
  }

  private val actionReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context?, intent: Intent?) {
      when (intent?.action) {
        ACTION_PREV -> onMediaAction?.invoke("prev")
        ACTION_TOGGLE -> {
          if (isWebAudioMode) {
            if (isPlayingActive) {
              evalBgJs("window.__ytPause && window.__ytPause();")
            } else {
              evalBgJs("window.__ytResume && window.__ytResume();")
            }
          }
          onMediaAction?.invoke("toggle")
        }
        ACTION_NEXT -> onMediaAction?.invoke("next")
      }
    }
  }

  override fun onCreate() {
    super.onCreate()
    notifManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager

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

    mediaSession = MediaSession(this, "MikifyMediaSession").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() {
          if (isWebAudioMode) {
            evalBgJs("window.__ytResume && window.__ytResume();")
          }
          onMediaAction?.invoke("play")
        }

        override fun onPause() {
          if (isWebAudioMode) {
            evalBgJs("window.__ytPause && window.__ytPause();")
          }
          onMediaAction?.invoke("pause")
        }

        override fun onSkipToNext() {
          onMediaAction?.invoke("next")
        }

        override fun onSkipToPrevious() {
          onMediaAction?.invoke("prev")
        }

        override fun onStop() {
          onMediaAction?.invoke("pause")
        }

        override fun onSeekTo(pos: Long) {
          val clamped = pos.coerceAtLeast(0L)
          currentPositionMs = clamped
          if (isWebAudioMode) {
            evalBgJs("window.__ytSeek && window.__ytSeek(${clamped / 1000.0});")
          }
          publishPlaybackState(isPlayingActive, clamped)
          onMediaAction?.invoke("seek:$clamped")
        }
      })
      isActive = true
    }

    val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
    wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Mikify::PlaybackWakeLock")

    val filter = IntentFilter().apply {
      addAction(ACTION_PREV)
      addAction(ACTION_TOGGLE)
      addAction(ACTION_NEXT)
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      registerReceiver(actionReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
    } else {
      @Suppress("UnspecifiedRegisterReceiverFlag")
      registerReceiver(actionReceiver, filter)
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      ACTION_STOP -> {
        isPlayingActive = false
        releaseWakeLock()
        abandonAudioFocus()
        val pbState = PlaybackState.Builder()
          .setState(PlaybackState.STATE_STOPPED, 0L, 0.0f)
          .build()
        mediaSession.setPlaybackState(pbState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
          stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
          @Suppress("DEPRECATION")
          stopForeground(true)
        }
        stopSelf()
      }
      ACTION_UPDATE -> {
        val title = intent.getStringExtra(EXTRA_TITLE) ?: "Mikify"
        val artist = intent.getStringExtra(EXTRA_ARTIST) ?: ""
        val album = intent.getStringExtra(EXTRA_ALBUM) ?: ""
        val artworkUrl = intent.getStringExtra(EXTRA_ARTWORK) ?: ""
        val isPlaying = intent.getBooleanExtra(EXTRA_IS_PLAYING, false)
        val durationMs = intent.getLongExtra(EXTRA_DURATION_MS, 0L)
        val posMs = intent.getLongExtra(EXTRA_POSITION_MS, -1L)
        val isWebAudio = intent.getBooleanExtra(EXTRA_IS_WEB_AUDIO, false)
        isWebAudioMode = isWebAudio
        if (durationMs > 0L) currentDurationMs = durationMs
        if (posMs >= 0L) currentPositionMs = posMs

        isPlayingActive = isPlaying
        if (isPlaying) {
          if (isWebAudio) {
            abandonAudioFocus()
          } else {
            requestAudioFocus()
          }
          acquireWakeLock()
        } else {
          releaseWakeLock()
        }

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

          publishPlaybackState(isPlaying, currentPositionMs)

          val notif = buildNotification(title, artist, bmp, isPlaying)
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
          } else {
            startForeground(NOTIF_ID, notif)
          }
        }
      }
      ACTION_YT_PLAY -> {
        val videoId = intent.getStringExtra(EXTRA_VIDEO_ID) ?: return START_NOT_STICKY
        val vol = intent.getIntExtra(EXTRA_VOLUME, 100).coerceIn(0, 100)
        isWebAudioMode = true
        isPlayingActive = true
        abandonAudioFocus()
        acquireWakeLock()
        pendingVideoId = videoId
        pendingVolume = vol
        mainHandler.post {
          ensureBgWebView()
          if (bgPageReady) {
            evalBgJs("window.__ytLoad && window.__ytLoad('$videoId', $vol);")
          }
        }
      }
      ACTION_YT_PAUSE -> {
        isPlayingActive = false
        releaseWakeLock()
        evalBgJs("window.__ytPause && window.__ytPause();")
      }
      ACTION_YT_RESUME -> {
        abandonAudioFocus()
        acquireWakeLock()
        isPlayingActive = true
        evalBgJs("window.__ytResume && window.__ytResume();")
      }
      ACTION_YT_SEEK -> {
        val seekMs = intent.getIntExtra(EXTRA_SEEK_MS, 0).coerceAtLeast(0)
        currentPositionMs = seekMs.toLong()
        publishPlaybackState(isPlayingActive, currentPositionMs)
        evalBgJs("window.__ytSeek && window.__ytSeek(${seekMs / 1000.0});")
      }
      ACTION_YT_VOLUME -> {
        val vol = intent.getIntExtra(EXTRA_VOLUME, 100).coerceIn(0, 100)
        pendingVolume = vol
        evalBgJs("window.__ytSetVolume && window.__ytSetVolume($vol);")
      }
      ACTION_YT_STOP -> {
        isWebAudioMode = false
        isPlayingActive = false
        releaseWakeLock()
        evalBgJs("window.__ytStop && window.__ytStop();")
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    isPlayingActive = false
    releaseWakeLock()
    abandonAudioFocus()
    try {
      unregisterReceiver(actionReceiver)
    } catch (_: Exception) {
    }
    mediaSession.isActive = false
    mediaSession.release()
    executor.shutdownNow()
    mainHandler.post {
      try {
        bgWebView?.stopLoading()
        bgWebView?.destroy()
      } catch (_: Exception) {
      }
      bgWebView = null
      bgPageReady = false
    }
    super.onDestroy()
  }

  private fun evalBgJs(script: String) {
    mainHandler.post {
      bgWebView?.evaluateJavascript(script, null)
    }
  }

  @SuppressLint("SetJavaScriptEnabled")
  private fun ensureBgWebView() {
    if (bgWebView != null) return
    val bgUrl = "https://tauri.localhost/__mikify_yt_bg.html"
    val html = """
      <!DOCTYPE html>
      <html>
      <head>
        <meta name="viewport" content="width=device-width,initial-scale=1">
        <meta name="referrer" content="strict-origin-when-cross-origin">
      </head>
      <body style="margin:0;background:#000;">
        <div id="player"></div>
        <script src="https://www.youtube.com/iframe_api"></script>
        <script>
          var player = null;
          var timer = null;
          var seekWatchdog = null;
          var seekingTargetSec = null;
          var seekingSince = 0;
          var currentVideoId = null;
          var wantPlaying = false;
          var pendingId = null;
          var pendingVol = 100;
          function clearSeekWatchdog() {
            if (seekWatchdog) {
              clearTimeout(seekWatchdog);
              seekWatchdog = null;
            }
          }
          function startTimer() {
            if (timer) clearInterval(timer);
            timer = setInterval(function() {
              if (player && player.getPlayerState && player.getPlayerState() === 1) {
                var posSec = player.getCurrentTime() || 0;
                var durSec = player.getDuration() || 0;
                if (seekingTargetSec !== null) {
                  if (Math.abs(posSec - seekingTargetSec) <= 8 || (Date.now() - seekingSince) >= 3500) {
                    seekingTargetSec = null;
                  } else {
                    return;
                  }
                }
                YtBgBridge.onProgress(Math.round(posSec * 1000), Math.round(durSec * 1000));
              }
            }, 300);
          }
          window.onYouTubeIframeAPIReady = function() {
            YtBgBridge.onReady();
            if (pendingId) {
              window.__ytLoad(pendingId, pendingVol);
              pendingId = null;
            }
          };
          function mountPlayer(videoId, startSec, autoPlay) {
            clearSeekWatchdog();
            if (timer) {
              clearInterval(timer);
              timer = null;
            }
            try {
              if (player && player.destroy) player.destroy();
            } catch (e) {}
            player = null;
            var el = document.getElementById('player');
            if (!el) {
              el = document.createElement('div');
              el.id = 'player';
              document.body.appendChild(el);
            }
            player = new YT.Player('player', {
              width: '320',
              height: '180',
              videoId: videoId,
              playerVars: {
                autoplay: autoPlay ? 1 : 0,
                controls: 0,
                rel: 0,
                playsinline: 1,
                start: Math.max(0, Math.floor(startSec || 0)),
                origin: 'https://tauri.localhost'
              },
              events: {
                onReady: function(ev) {
                  ev.target.setVolume(pendingVol);
                  startTimer();
                  if (autoPlay && wantPlaying) {
                    ev.target.playVideo();
                  }
                },
                onStateChange: function(ev) {
                  var d = Math.round((ev.target.getDuration() || 0) * 1000);
                  var p = Math.round((ev.target.getCurrentTime() || 0) * 1000);
                  if (ev.data === YT.PlayerState.PLAYING) {
                    if (seekingTargetSec !== null) {
                      if (Math.abs((p / 1000) - seekingTargetSec) <= 8 || (Date.now() - seekingSince) >= 3500) {
                        seekingTargetSec = null;
                        clearSeekWatchdog();
                      } else {
                        return;
                      }
                    } else {
                      clearSeekWatchdog();
                    }
                    YtBgBridge.onState('playing', p, d);
                  } else if (ev.data === YT.PlayerState.PAUSED) {
                    if (seekingTargetSec !== null && (Date.now() - seekingSince) < 3500) {
                      return;
                    }
                    YtBgBridge.onState('paused', p, d);
                  } else if (ev.data === YT.PlayerState.ENDED) {
                    clearSeekWatchdog();
                    seekingTargetSec = null;
                    wantPlaying = false;
                    YtBgBridge.onEnded();
                  }
                },
                onError: function(ev) {
                  clearSeekWatchdog();
                  YtBgBridge.onError(ev.data || 0);
                }
              }
            });
          }
          window.__ytLoad = function(videoId, vol) {
            pendingVol = vol;
            currentVideoId = videoId;
            wantPlaying = true;
            seekingTargetSec = null;
            clearSeekWatchdog();
            if (!window.YT || !window.YT.Player) {
              pendingId = videoId;
              return;
            }
            if (player) {
              player.setVolume(vol);
              player.loadVideoById(videoId);
              player.playVideo();
              return;
            }
            mountPlayer(videoId, 0, true);
          };
          window.__ytPause = function() {
            wantPlaying = false;
            clearSeekWatchdog();
            if (player && player.pauseVideo) player.pauseVideo();
          };
          window.__ytResume = function() {
            wantPlaying = true;
            if (player && player.playVideo) player.playVideo();
          };
          window.__ytSeek = function(sec) {
            clearSeekWatchdog();
            if (!player || !player.seekTo) return;
            var dur = player.getDuration ? (player.getDuration() || 0) : 0;
            var cur = player.getCurrentTime ? (player.getCurrentTime() || 0) : 0;
            var target = Math.max(0, dur > 0 ? Math.min(sec, dur) : sec);
            seekingTargetSec = target;
            seekingSince = Date.now();
            if (Math.abs(target - cur) > 15 && currentVideoId) {
              mountPlayer(currentVideoId, target, wantPlaying);
              if (!wantPlaying) {
                YtBgBridge.onState('paused', Math.round(target * 1000), Math.round(dur * 1000));
              }
              return;
            }
            player.seekTo(target, true);
            if (wantPlaying && player.playVideo) {
              player.playVideo();
            }
            seekWatchdog = setTimeout(function() {
              if (!wantPlaying || !player || !currentVideoId) return;
              var st = player.getPlayerState ? player.getPlayerState() : -1;
              var nowPos = player.getCurrentTime ? (player.getCurrentTime() || 0) : 0;
              if (st !== 1 || Math.abs(nowPos - target) > 5) {
                mountPlayer(currentVideoId, target, true);
              }
            }, 1500);
          };
          window.__ytSetVolume = function(vol) { if (player && player.setVolume) player.setVolume(vol); };
          window.__ytStop = function() {
            wantPlaying = false;
            clearSeekWatchdog();
            if (player && player.stopVideo) player.stopVideo();
          };
        </script>
      </body>
      </html>
    """.trimIndent()

    val wv = BackgroundWebView(this).apply {
      settings.javaScriptEnabled = true
      settings.domStorageEnabled = true
      settings.mediaPlaybackRequiresUserGesture = false
      CookieManager.getInstance().setAcceptCookie(true)
      CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
      webViewClient = object : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
          if (request?.url?.toString() == bgUrl) {
            return WebResourceResponse("text/html", "UTF-8", html.byteInputStream())
          }
          return super.shouldInterceptRequest(view, request)
        }
      }
      webChromeClient = WebChromeClient()
      addJavascriptInterface(object {
        @JavascriptInterface
        fun onReady() {
          bgPageReady = true
          val vid = pendingVideoId
          if (vid != null) {
            evalBgJs("window.__ytLoad && window.__ytLoad('$vid', $pendingVolume);")
          }
        }

        @JavascriptInterface
        fun onState(state: String, posMs: Long, durMs: Long) {
          val playing = state == "playing"
          isPlayingActive = playing
          if (posMs >= 0L) currentPositionMs = posMs
          if (durMs > 0L) currentDurationMs = durMs
          if (playing) {
            abandonAudioFocus()
            acquireWakeLock()
          } else {
            releaseWakeLock()
          }
          publishPlaybackState(playing, currentPositionMs)
          onYtBgEvent?.invoke("window.__mikifyYtBgState && window.__mikifyYtBgState('$state', $posMs, $durMs);")
        }

        @JavascriptInterface
        fun onProgress(posMs: Long, durMs: Long) {
          if (posMs >= 0L) currentPositionMs = posMs
          if (durMs > 0L) currentDurationMs = durMs
          if (isPlayingActive) {
            val now = android.os.SystemClock.elapsedRealtime()
            val expected = lastPublishedPosMs + (now - lastPublishedAtMs)
            if (kotlin.math.abs(posMs - expected) > 2000L) {
              publishPlaybackState(true, posMs)
            }
          }
          onYtBgEvent?.invoke("window.__mikifyYtBgProgress && window.__mikifyYtBgProgress($posMs, $durMs);")
        }

        @JavascriptInterface
        fun onEnded() {
          onYtBgEvent?.invoke("window.__mikifyYtBgEnded && window.__mikifyYtBgEnded();")
        }

        @JavascriptInterface
        fun onError(code: Int) {
          onYtBgEvent?.invoke("window.__mikifyYtBgError && window.__mikifyYtBgError($code);")
        }
      }, "YtBgBridge")
      measure(
        View.MeasureSpec.makeMeasureSpec(320, View.MeasureSpec.EXACTLY),
        View.MeasureSpec.makeMeasureSpec(180, View.MeasureSpec.EXACTLY),
      )
      layout(0, 0, 320, 180)
      dispatchWindowVisibilityChanged(View.VISIBLE)
      onResume()
      resumeTimers()
    }
    bgWebView = wv
    wv.loadUrl(bgUrl)
  }

  override fun onBind(intent: Intent?): IBinder? = null

  private fun publishPlaybackState(isPlaying: Boolean, positionMs: Long) {
    val safePos = positionMs.coerceAtLeast(0L)
    val stateCode = if (isPlaying) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
    val actions = PlaybackState.ACTION_PLAY or
      PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or
      PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS or
      PlaybackState.ACTION_SEEK_TO
    val pbState = PlaybackState.Builder()
      .setActions(actions)
      .setState(stateCode, safePos, if (isPlaying) 1.0f else 0.0f)
      .build()
    mediaSession.setPlaybackState(pbState)
    lastPublishedPosMs = safePos
    lastPublishedAtMs = android.os.SystemClock.elapsedRealtime()
  }

  private fun acquireWakeLock() {
    try {
      if (wakeLock?.isHeld == false) {
        wakeLock?.acquire(4 * 60 * 60 * 1000L) // 4h safety cap
      }
    } catch (_: Exception) {
    }
  }

  private fun releaseWakeLock() {
    try {
      if (wakeLock?.isHeld == true) {
        wakeLock?.release()
      }
    } catch (_: Exception) {
    }
  }

  private fun requestAudioFocus() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      if (focusRequest == null) {
        val attrs = AudioAttributes.Builder()
          .setUsage(AudioAttributes.USAGE_MEDIA)
          .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
          .build()
        focusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
          .setAudioAttributes(attrs)
          .setOnAudioFocusChangeListener { change ->
            if (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
              onMediaAction?.invoke("pause")
            }
          }
          .build()
      }
      focusRequest?.let { audioManager.requestAudioFocus(it) }
    } else {
      @Suppress("DEPRECATION")
      audioManager.requestAudioFocus(null, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN)
    }
  }

  private fun abandonAudioFocus() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      focusRequest?.let { audioManager.abandonAudioFocusRequest(it) }
    }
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
  private fun buildNotification(title: String, artist: String, bmp: Bitmap?, isPlaying: Boolean): Notification {
    val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
    val contentIntent = PendingIntent.getActivity(this, 0, launchIntent, flags)

    val prevIntent = PendingIntent.getBroadcast(this, 1, Intent(ACTION_PREV).setPackage(packageName), flags)
    val toggleIntent = PendingIntent.getBroadcast(this, 2, Intent(ACTION_TOGGLE).setPackage(packageName), flags)
    val nextIntent = PendingIntent.getBroadcast(this, 3, Intent(ACTION_NEXT).setPackage(packageName), flags)

    val toggleIcon = if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play
    val toggleLabel = if (isPlaying) "Pause" else "Play"

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Notification.Builder(this, CHANNEL_ID)
    } else {
      @Suppress("DEPRECATION")
      Notification.Builder(this)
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

    return builder.build()
  }
}
