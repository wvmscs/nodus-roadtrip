// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Roadtrip on Android: a web view on the Roadtrip page, served by the node of the
// NodusRetis app (its partner service, reserved to apps of the same publisher). Roadtrip
// has no B2 node of its own: without NodusRetis, it asks to install it.
//
// What a web view does not do alone, the activity does: the reading aloud (TextToSpeech,
// behind the page's speechSynthesis), the buttons of the headset (a media session, behind
// the page's navigator.mediaSession), the permissions of the position and the microphone,
// and a foreground service that keeps the ride going with the screen locked.
package org.nodusretis.roadtrip

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.speech.tts.TextToSpeech
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import android.util.Log
import android.view.Gravity
import android.view.WindowManager
import android.webkit.GeolocationPermissions
import android.webkit.JavascriptInterface
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.LinearLayout
import android.widget.TextView
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.Locale

class MainActivity : Activity() {
    private lateinit var web: WebView
    private var tts: TextToSpeech? = null
    private var session: MediaSessionCompat? = null
    private var bound = false
    private val main = Handler(Looper.getMainLooper())
    /** What waits for an answer of the user about a permission. */
    private val waiting = mutableMapOf<Int, (Boolean) -> Unit>()
    private var nextRequest = 1

    private val answers = Messenger(object : Handler(Looper.getMainLooper()) {
        override fun handleMessage(msg: Message) {
            if (msg.what != OPEN) return
            val url = msg.data.getString("url")
            val code = msg.data.getString("code")
            if (url != null && code != null) {
                web.loadUrl("$url#code=${Uri.encode(code)}")
            } else {
                notice(texts().refused + "\n\n" + (msg.data.getString("error") ?: ""))
            }
        }
    })

    private val link = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, service: IBinder) {
            val open = Message.obtain(null, OPEN)
            open.replyTo = answers
            try {
                Messenger(service).send(open)
            } catch (e: Exception) {
                notice(texts().refused + "\n\n" + e)
            }
        }

        override fun onServiceDisconnected(name: ComponentName) {
            // NodusRetis stopped: Android binds again when it comes back.
            Log.w(LOG, "NodusRetis gone")
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (BuildConfig.WEB_DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.settings.domStorageEnabled = true
        web.settings.databaseEnabled = true
        web.settings.mediaPlaybackRequiresUserGesture = false
        web.settings.setGeolocationEnabled(true)
        web.addJavascriptInterface(Bridge(), "RoadtripAndroid")
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(web, SHIM, setOf("*"))
        }
        web.webViewClient = object : WebViewClient() {
            override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                    view.evaluateJavascript(SHIM, null)
                }
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onGeolocationPermissionsShowPrompt(
                origin: String,
                callback: GeolocationPermissions.Callback,
            ) {
                ask(Manifest.permission.ACCESS_FINE_LOCATION) { ok ->
                    callback.invoke(origin, ok, false)
                    // The position is shared: the ride goes on with the screen locked.
                    if (ok) RideService.start(this@MainActivity)
                }
            }

            override fun onPermissionRequest(request: PermissionRequest) {
                if (request.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) {
                    ask(Manifest.permission.RECORD_AUDIO) { ok ->
                        if (ok) request.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) else request.deny()
                    }
                } else {
                    request.deny()
                }
            }
        }
        setContentView(web)
        tts = TextToSpeech(this) { status -> if (status != TextToSpeech.SUCCESS) tts = null }
        headset()
        connect()
    }

    override fun onDestroy() {
        if (bound) unbindService(link)
        RideService.stop(this)
        session?.release()
        tts?.shutdown()
        web.destroy()
        super.onDestroy()
    }

    /** Binds to the partner service of the NodusRetis app, or says to install it. */
    private fun connect() {
        val found = if (Build.VERSION.SDK_INT >= 33) {
            packageManager.queryIntentServices(Intent(ACTION), PackageManager.ResolveInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            packageManager.queryIntentServices(Intent(ACTION), 0)
        }
        // The published app first, then a lab build.
        val service = found.map { it.serviceInfo }.sortedBy { it.packageName.length }.firstOrNull()
        if (service == null) {
            notice(texts().install)
            return
        }
        val intent = Intent(ACTION).setComponent(ComponentName(service.packageName, service.name))
        bound = try {
            bindService(intent, link, Context.BIND_AUTO_CREATE or Context.BIND_IMPORTANT)
        } catch (e: SecurityException) {
            // Not signed by the same publisher: Android refuses the binding.
            notice(texts().refused + "\n\n" + e.message)
            false
        }
    }

    /** A message instead of the page. */
    private fun notice(text: String) {
        val view = TextView(this)
        view.text = text
        view.textSize = 20f
        view.setPadding(48, 48, 48, 48)
        view.gravity = Gravity.CENTER
        view.setTextColor(Color.WHITE)
        val box = LinearLayout(this)
        box.setBackgroundColor(Color.BLACK)
        box.gravity = Gravity.CENTER
        box.addView(view)
        setContentView(box)
    }

    /** Asks for a permission when it is missing, then calls `then` with the answer. */
    private fun ask(permission: String, then: (Boolean) -> Unit) {
        if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
            then(true)
            return
        }
        val id = nextRequest++
        waiting[id] = then
        requestPermissions(arrayOf(permission), id)
    }

    override fun onRequestPermissionsResult(id: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(id, permissions, results)
        waiting.remove(id)?.invoke(results.isNotEmpty() && results[0] == PackageManager.PERMISSION_GRANTED)
    }

    /**
     * The buttons of the headset reach the page as the actions of its media session:
     * play/pause (talk, answer) and next/previous track (a voice command).
     */
    private fun headset() {
        val s = MediaSessionCompat(this, "Roadtrip")
        s.setCallback(object : MediaSessionCompat.Callback() {
            override fun onPlay() = media("play")
            override fun onPause() = media("pause")
            override fun onStop() = media("stop")
            override fun onSkipToNext() = media("nexttrack")
            override fun onSkipToPrevious() = media("previoustrack")
        })
        s.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setActions(
                    PlaybackStateCompat.ACTION_PLAY or PlaybackStateCompat.ACTION_PAUSE or
                        PlaybackStateCompat.ACTION_PLAY_PAUSE or PlaybackStateCompat.ACTION_STOP or
                        PlaybackStateCompat.ACTION_SKIP_TO_NEXT or PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS,
                )
                .setState(PlaybackStateCompat.STATE_PLAYING, 0, 1f)
                .build(),
        )
        s.isActive = true
        session = s
    }

    private fun media(action: String) {
        main.post { web.evaluateJavascript("window.__rtMedia && window.__rtMedia('$action')", null) }
    }

    /** Called by the page (the shim's speechSynthesis). */
    inner class Bridge {
        /** The last text the phone's voice took: what a test reads. */
        @Volatile private var last = ""

        @JavascriptInterface
        fun speak(text: String, lang: String) {
            val t = tts ?: return
            if (lang.isNotEmpty()) t.language = Locale.forLanguageTag(lang)
            if (t.speak(text, TextToSpeech.QUEUE_FLUSH, null, "roadtrip") == TextToSpeech.SUCCESS) last = text
        }

        @JavascriptInterface
        fun lastSpoken(): String = last

        @JavascriptInterface
        fun cancel() {
            tts?.stop()
        }
    }

    private class Texts(val install: String, val refused: String)

    private fun texts(): Texts =
        if (Locale.getDefault().language == "fr") {
            Texts(
                "Roadtrip a besoin de l'application NodusRetis.\n\nInstallez NodusRetis, ouvrez-la une fois, puis rouvrez Roadtrip.",
                "NodusRetis n'a pas pu ouvrir Roadtrip. Ouvrez NodusRetis une fois, puis rouvrez Roadtrip.",
            )
        } else {
            Texts(
                "Roadtrip needs the NodusRetis app.\n\nInstall NodusRetis, open it once, then open Roadtrip again.",
                "NodusRetis could not open Roadtrip. Open NodusRetis once, then open Roadtrip again.",
            )
        }

    companion object {
        private const val LOG = "Roadtrip"
        private const val ACTION = "org.nodusretis.action.PARTNER_PAGE"
        private const val OPEN = 1

        /**
         * Before the page's scripts: speechSynthesis reads aloud with the phone's voice, and
         * the media session's actions come from the headset (the web view has neither).
         */
        private val SHIM = """
            (() => {
              if (!window.RoadtripAndroid || window.__rtMedia) return;
              class Utterance { constructor(text) { this.text = text || ""; this.lang = ""; } }
              window.SpeechSynthesisUtterance = Utterance;
              const synth = {
                speaking: false, pending: false, paused: false,
                speak(u) { RoadtripAndroid.speak(String(u.text), String(u.lang || "")); },
                cancel() { RoadtripAndroid.cancel(); },
                pause() {}, resume() {}, getVoices() { return []; },
                addEventListener() {}, removeEventListener() {},
              };
              Object.defineProperty(window, "speechSynthesis", { value: synth, configurable: true });
              const handlers = {};
              window.__rtMedia = (action) => { const h = handlers[action]; if (h) h({ action }); };
              if (!window.MediaMetadata) window.MediaMetadata = class { constructor(m) { Object.assign(this, m); } };
              const session = navigator.mediaSession || { metadata: null };
              const native = session.setActionHandler ? session.setActionHandler.bind(session) : null;
              session.setActionHandler = (action, h) => {
                handlers[action] = h;
                try { if (native) native(action, h); } catch (e) {}
              };
              if (!navigator.mediaSession) {
                Object.defineProperty(navigator, "mediaSession", { value: session, configurable: true });
              }
            })();
        """.trimIndent()
    }
}
